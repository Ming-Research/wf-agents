//! The agents' rounds, run with the agents' program of the account each runs under (crate `program`): each round one run of
//! the program, in the work's worktree,
//! in the session of the cell's line, told its message on its standard input, with the form of return of its line,
//! made of the flow and the files beside the flows and so the same for every round of every cell of the line
//! ([`flow::form`]), and the same system prompt for every round of a line ([`system`](crate::system)), made from the
//! files beside the flows, which says what the line may run as its permissions give it to the program
//! (`permissions`). The system prompt and the form are made as a session begins and kept with it, alike, so that every
//! round of the session is given those it began with, whatever the work's branch or the flow installed has changed
//! since; a round whose system prompt or form cannot be made, as for a file of the project's that is not in the
//! worktree, fails, saying why. Where a new session of a line would begin with other ones now, or with ones that cannot
//! be made, the policy the agents give says so, and the line begins a new session at its next round. What came back is
//! read against the cell the round was entered for ([`returns`](crate::returns)). How many run at once is the engine's
//! to bound: it gives at most as many rounds at once as the settings give slots, and holds the others back in its own
//! order.
//!
//! A round is run with the project of its work's item ([`crate::projects`]): its declaration, the settings its texts
//! name filled from it, and main's head as its host last gave it. A round of a work whose item has no project the
//! settings name, or whose project is held for its declaration, fails, saying so.
//!
//! A round fails, handing in nothing, where the worktree is not there, the program cannot be started, or its stream
//! holds no return of the form: neither one the program took, nor, where it gave up on the return, its last attempt at
//! one, as its reader rebuilds it from the stream (`cli::Stream`); a return the stream holds is read however the program
//! exited. The kind of its cause is told apart from what the program reported ([`failure`](crate::failure)): a
//! program that cannot be started cannot run, a return not of the form could not be read, and a round that failed
//! before its program ran failed for a cause no kind tells apart. It is not tried again here: the engine handles it as
//! its kind says. A round that fails takes what the result the program printed says it cost, as any round does, and
//! is held to the budget as any round is, its work paused where it went over; where the program printed nothing that
//! reads as a result, what the round took is not known, and is recorded as nothing. Stopped while its program runs in
//! this process, the program's process group is sent TERM, and KILL after three seconds, and the round ends with
//! nothing handed in, having taken what its stream says: its result where it printed one, else its calls at their
//! models' prices.
//!
//! The program is given an environment of its own, not the engine's (`cli::environment`), and in it the program's
//! directory, the engine's (`account::profile`) or, for an account of a login, that account's own, its home, the
//! engine's and empty (`account::home`), and the credential of the account the round was handed out with, as what keeps
//! the tokens gives it as the round begins; one it cannot give, or none where the round was handed out with no account,
//! fails the round as a command line that cannot run, in its words, nothing being run (decision
//! no-default-credential). A keep-warm ping runs under the account it is handed out with, which its session's last call
//! ran under, and a fork under its session's account, or under the one in use where that one was removed, the session
//! ran under none, or that one is at its usage limit, which it says; a fork that meets the usage limit of its session's
//! account, which the engine did not know of, is asked once more under the one in use, saying so. What the program's
//! stream says of the usage of the account a round, a ping or a fork runs under is said to the loop under that account,
//! a round's as each rate limit event comes. Which of its line's
//! sessions a round runs in, and whether it begins it, is counted from the work's records (`cli::in_session`); what it
//! is sent is what the context manager fills into that session (crate `context`): what the session lacks, or, where the
//! program begins the session under its id, everything from the top, and what each try's message fills is said to the
//! loop before the program is given it, so that it is recorded. A session the program no longer has is begun again
//! under its id, and that is said to the loop at once, so that it is recorded with why. Where the program compacts the
//! session during the round, a hook marks the compaction. The round counts it and tells the loop. The session
//! continues from the program's summary and a reminder from the tools it can request. After each use of a tool
//! another hook gives the session what the owner said to the round
//! while it runs, where the runner put it in the round's files (`cli::Words`).
//!
//! The program's environment ends with the variables the flows give every agent's program (`agents/refused.toml`), so
//! that each start of it has them, whichever way it is started (decision agents-cannot-push-however-it-is-written).
//!
//! A round given again after the process of the engine that gave it ended while a try of it ran goes on from that try,
//! where its program said it began, reached the service or printed its result: what the try kept of its stream is read
//! as the end of a try that ended by itself, a return there taken as any, and any other end a crash, which fails the
//! round in passing, saying the engine ended before it saw the program end; what the records do not hold of the try,
//! its measures, its compactions and that the service answered it, is told once, as any try's is, and nothing is given
//! the session again, taken in from main or read of the branch as the round begins, what the try committed being the
//! round's. The try is read before anything that can end the round here, so that a round that now fails before its
//! program runs, as for a level the settings no longer have, takes what the try took. Only a try whose program said
//! none of these, as one the engine ended before it read its message, is given again, told the same. A round stopped
//! after that process ended takes what such a try took, as its stream says (its result's spend where it printed one,
//! else its calls at their prices), and tells what the records do not hold of it, but takes no return from it.
//!
//! As a round of a line that may change the work ends with a return of either kind, the engine looks at what the work's
//! branch changes under the paths the project protects, and asks the owner by itself where it is a change not asked of
//! yet, beside the return, each file with why the work says it is needed; where a file of it, or of the expected values,
//! has no reason, the return is found wanting for each such file, and so sent back, and nothing is asked
//! ([`protected`](crate::protected), [`expected`](crate::expected)). As a round of a line that changes only the project's tests ends with a return of
//! either kind, what differs from what the round was handed, the commit it began on, which the engine kept before the
//! round's program was started, to its head as the round ended is held to the tests, and the return is found wanting
//! for each file that is none of them; a look that cannot be made, a read of the branch that failed among them, fails
//! the round ([`tests_only`](crate::tests_only)). As a
//! round of a line that may change the work ends with a return of either kind, the return is found wanting where the
//! worktree holds anything not committed that git does not ignore, a file git does not track among it, or a merge begun
//! and not committed: a cell that waits for its results leaves the worktree to whichever cell runs next. As a round of a
//! line that may change more than the project's tests ends with a return of either kind, the return is found wanting for
//! each fault in the forms of the design tree's files, where the work's change against main changes the tree; a look
//! that cannot be made fails the round ([`tree`](crate::tree)).
//!
//! Before the first round of the first run of a cell that takes main in, the work's branch takes in main's head as the
//! host last gave it; before that of a later run it is only tried for a conflict, and left out where it has none
//! ([`catch_up`](crate::catch_up)). What came of it is kept beside the run's rounds before the round
//! is told it; a round of the run given again, or another of its rounds given its task, is told what was kept, and
//! nothing is taken in again for the run. The branch's data, its design tree and the work's head, are read after that,
//! in the round that took main in, and after the round's program ended, where they may have changed
//! ([`branch`](crate::branch)): what is read as main is taken in is the outside's, put into the round; what is read as
//! the round ends is what it committed, handed in with its return, where its line may change the work and the return
//! does the cell's work (a round that asks for calls hands in none of it, and its commit is read by the round that ends
//! the cell's work), and the outside's where it only reads, but while a cell that may change the work waits for the
//! results of calls no read takes the head or the design tree, whichever round or act reads, but the one that ends that
//! cell's work.
//!
//! Each round runs on the model and at the reasoning effort of its item's level, or of a level above it where its
//! cell's line says so, under the account it was handed out with (`Settings::ran_on`); a round whose item's level the
//! settings no longer allow fails, saying so. What each try runs on is said to the loop as it begins, and recorded in
//! the work's records: the account by its name, the one its token is given of, so that what is recorded and what is
//! given are one.
//!
//! What each round was told and the program's stream are kept for reading, in `rounds/<work>/<run>-<round>` in the
//! data directory: `.message.md` and `.stream.jsonl` for its first try, `.message.2.md` and `.stream.2.jsonl` for the
//! next, and so on, the stream written as it comes, and a message told again, as to a try after one whose program took
//! nothing in, kept as a second name of the file an earlier try of the round keeps it in, so that it is stored once;
//! `.entered.json`, `.entered.2.json` and on what each try runs on and fills into its session, kept before its message;
//! `.compacted` holds a byte for each compaction of the session during the round. `.words.json` holds what waits for
//! the hook, `.given.1.json` and on what the hook gave, and `.said.json` the versions of the owner's words each says.
//! The program's process group is stopped as the process of the engine ends, however it ends ([`process`]), and is
//! written in `.pgid` there while the program runs; a group left named there all the same by a process of the engine
//! that ended is stopped before the round is run again, or before the round's stop ends it, so that a session has one
//! program at a time and a stopped round's program does not run on. What a program that ends by itself leaves running
//! in its group is stopped as it ends, and counted with its try.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use decide::run::{Failure, Unmet};
use decide::{BlockId, CellId, HaltId, Pauser, RunId, Seq};
use driver::history::LastRefusal;
use driver::prices::{Priced, Prices};
use driver::{Going, Instead, Policy, Reported};
use engine::Came;
use flow::agents::Declaration;
use serde::{Deserialize, Serialize};
use service::{
    Clock, Doings, Fork, ForkDiagnostic, ForkEnd, ForkFailed, ForkFile, ForkIo, ForkLeft, ForkPreparation, ForkPreview,
    ForkProblem, ForkProgress, Forked, Mark, Ping, PingReply, PreviewCache, ResendProblem, Round, RoundReply, Rounds,
    SystemClock, Teller, Telling, Tokens, Told,
};
use store::WorkNumber;
use tokio::process::Command;
use tokio::sync::oneshot;
use uuid::Uuid;
use work::{Back, Fill, Measures, RanAs, RanOn, Spent, Time, Took, Why, Work};

use crate::account::Credential;
use crate::batch_branch;
use crate::catch_up::{self, CaughtUp};
use crate::cli::{self, InSession, Words};
use crate::commit_lines::{self, Whose};
use crate::held::{Failing, Held, Stop};
use crate::permissions::{self, Permissions, Told as _};
use crate::process::{self, Ran};
use crate::programs::{Git, Purpose};
use crate::settings::{Programs, Project, Settings};
use crate::{
    account, acts, branch, expected, failure, follows, git, head, kept, protected, restoring, returns, session, system,
    tests_only, tools,
};
use program::refuse::Guard;
use program::{Begin, NoReturnKind, Program, Registry, RoundStart};
use service::Swap;

mod rehearsal;
mod tree_trial;

/// What is written beside the flows, which every flow shares: the words the agents are sent, and the definitions the
/// form of a return is made of.
type Beside = flow::agents::Agents;

/// The directory in the data directory where what each round was told and what it returned are kept.
pub const ROUNDS: &str = "rounds";

/// The agents' rounds.
#[derive(Clone)]
pub struct Agents {
    inner: Arc<Inner>,
}

/// The agents' program a call runs with, which the binary registers, and what the settings give its table that a call
/// needs: the program of the account the call runs under ([`Inner::using`]).
struct Using {
    program: Arc<dyn Program>,
    command: String,
    warm_minutes: u64,
}

struct Inner {
    /// The settings in force, which a use takes as it begins and keeps to its end: a change of the settings put in force
    /// while the engine runs replaces them whole ([`Agents::put_in_force`]).
    settings: Arc<Swap<Settings>>,
    /// The agents' programs the engine's binary registers, by which each try is read and each round, fork and ping is
    /// run, with the program of the account it runs under.
    programs: Programs,
    data: PathBuf,
    installation: Uuid,
    /// The engine's own environment, of which a start of a program is given what a round is ([`cli::environment`]): the
    /// engine's, or a test's own.
    engine: Vec<(String, String)>,
    /// The temporary directory in which each work has its own ([`tools::work_dir`]), which its agents' programs are
    /// given and which holds the whole of each cut result a round is given: the machine's, or a test's own.
    temp: PathBuf,
    /// The engine's own program, which the hook before a use of a tool runs; an install puts the next one in its place.
    executable: String,
    /// Each project's, by its name, for the rounds of the works of its items: a project added while the engine runs is
    /// put in, one taken away is taken out ([`Agents::put_in_force`]).
    projects: Arc<Swap<crate::projects::Table<Of>>>,
    /// What is said of a result of the agents' program that cannot be read, in the words beside the flows: the same for
    /// every project, which a declaration does not change.
    program: flow::agents::ProgramWords,
    held: Held<(WorkNumber, RunId, usize), RoundReply>,
    /// The clock a usage limit's reset is read by, where the command line gives it as a time of day.
    clock: Arc<dyn Clock>,
    /// A lock for each line of a work, which is each session's program one at a time: a keep-warm ping of a line never
    /// runs beside a round of it, a round waits for a ping of its line to end, and a ping that finds a round of its line
    /// under way is given up. A fork holds it only where it begins at the session's end, which what a round or a ping
    /// writes after would change ([`Inner::fork`]); one that begins at a round's last message reads nothing of what
    /// comes after, and holds none. The rounds and pings of the work's other lines hold locks of their own.
    in_work: std::sync::Mutex<Locks>,
    /// A lock for each line of a work that the forks of its sessions hold, each for its whole run, so that the forks
    /// of one line run one after another: the first of a round's forks writes the session into the prompt cache for
    /// those after it to read, and the number each takes is free while it holds it. No round and no ping takes it.
    /// Beside them, under the empty name, which no line has, is each work's lock of the place of its worktree
    /// ([`Inner::place_lock`]).
    forks: std::sync::Mutex<Locks>,
    /// What the owner said to each round given and not yet ended that its hook is to give it, by the round; one
    /// telling of a round, or its end, at a time, so that what waits for its hook is known.
    said: std::sync::Mutex<Tellings>,
    /// The works whose rounds were stopped because the work was cancelled, whose branch is left as it is.
    cancelled: std::sync::Mutex<BTreeSet<WorkNumber>>,
    /// The rounds being stopped because the owner or the overseer ended them, by work, run and number.
    ended_by_hand: std::sync::Mutex<BTreeSet<(WorkNumber, RunId, usize)>>,
    /// What keeps the tokens of the accounts the rounds run under.
    tokens: Arc<dyn Tokens>,
}

/// The agents' program an account was added for, by its name; none where there is no account, whose call runs with no
/// program.
fn program_of(account: Option<&service::Account>) -> Option<&str> {
    account.map(|account| account.program.as_str())
}

/// Ends once whoever asked a fork has given it up, which is told by setting `cut`; never where the way to tell it was
/// dropped, as no one is left to give it up.
async fn given_up(mut cut: tokio::sync::watch::Receiver<bool>) {
    if cut.wait_for(|cut| *cut).await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// The lock of each line of each work, by the work and the line's name.
type Locks = BTreeMap<(WorkNumber, String), Arc<tokio::sync::Mutex<()>>>;

/// What the owner said to each round, by the round, each behind a lock of its own.
type Tellings = BTreeMap<(WorkNumber, RunId, usize), Arc<tokio::sync::Mutex<Said>>>;

/// Whether the round's program has ended, which hears nothing more: what the owner said to it, and what its hook gave
/// it, is in the round's files of words ([`Words`]).
#[derive(Default)]
struct Said {
    ended: bool,
}

/// What the round of this number of the run, of this cell, is given in place of the latest version of each block it
/// is given whose lines name entries of the design tree (`names_tree_entries`): the names under their files, as the tree in
/// the worktree at `dir` has them at the commit of the tree's latest version as the round began, by the block and the
/// version's place. None of a cell given no such block; each name said to be held by no tree where the tree has no
/// version.
async fn entries_given(
    flow: &flow::Compiled,
    work: &Work,
    run: RunId,
    number: usize,
    cell: &flow::CellSpec,
    dir: &Path,
    of: &Frozen,
) -> Result<BTreeMap<(BlockId, Seq), String>, String> {
    let mut given = BTreeMap::new();
    let naming: Vec<&BlockId> = (cell.given.iter().map(|g| &g.block))
        .filter(|block| flow.blocks.get(*block).is_some_and(|b| b.names_tree_entries))
        .collect();
    if naming.is_empty() {
        return Ok(given);
    }
    let format = &of.beside.acts.tree.format;
    // default: a round the records do not hold yet begins at the next place, which `work::sessions::start` documents,
    // so every version is before it.
    let began = work::sessions::began_at(work, run, number).unwrap_or_else(|| work.tick());
    // The latest version of the block written before the round began, read through the index kept of the records.
    let latest = |block: &BlockId| {
        let Some(at) = decide::latest_version(&work.records, block, Some(began)) else {
            return Ok::<_, String>(None);
        };
        Ok(work.content(block, at)?.map(|content| (at, content)))
    };
    let tree = (flow.blocks.iter()).find(|(_, b)| b.writers.outside.as_deref() == Some(crate::tree::TREE));
    let said = match tree {
        Some((block, _)) => latest(block)?,
        None => None,
    };
    let commit = said.as_ref().and_then(|(_, content)| crate::tree::commit_of(content));
    let words = &of.beside.given.entries;
    for block in naming {
        let Some((at, names)) = latest(block)? else {
            continue;
        };
        let text = crate::tree::entries(
            dir,
            &of.declared().declaration.tree,
            format,
            commit.as_deref(),
            &names,
            words,
        )
        .await?;
        given.insert((block.clone(), at), text);
    }
    Ok(given)
}

/// What a round is given of the results of the calls its run's rounds are given (`context::needs`), as a message gives
/// each, with the sentence that stands in its place where the round's results together pass the bound, and the whole of
/// each that `tools::wholes` names written to its file in `files` for this round alone (decision
/// a-cut-results-file-is-for-the-round-it-is-given-to): the file of no other call is written.
async fn calls_given(
    flow: &flow::Compiled,
    beside: &Beside,
    work: &Work,
    needs: &context::Needs,
    files: &Path,
) -> Result<BTreeMap<HaltId, context::GivenResult>, String> {
    let given_calls = || needs.calls.iter().copied();
    tools::keep_wholes(work, &beside.tools, files, given_calls()).await?;
    let mut results = tools::given(work, &beside.tools, &beside.results, files, given_calls());
    results.extend(tools::given_versions(flow, beside, work, files, given_calls()).await?);
    Ok(results)
}

/// What the round of this cell is given in place of each of these versions of each block it is given whose text is
/// what the project's CI found of the tests (`holds_test_results`): the version with what each test said cut as the
/// words of `run_tests` say, and where in it each cut put what it added to what the test said, by the block and the
/// version's place. The versions are those the round may be given (`context::needs`), so that no version is cut that no
/// round is sent. A version that says nothing past those words is not in it, and the records keep every version whole.
fn results_given(
    flow: &flow::Compiled,
    work: &Work,
    cell: &flow::CellSpec,
    beside: &Beside,
    versions: &BTreeSet<(BlockId, Seq)>,
) -> (context::Changes, context::Added) {
    let Some(tool) = beside.tools.get(crate::tools::RUN_TESTS) else {
        return Default::default();
    };
    let Some(words) = &tool.result else {
        return Default::default();
    };
    let tests = |block: &BlockId| {
        cell.given.iter().any(|g| &g.block == block) && flow.blocks.get(block).is_some_and(|b| b.holds_test_results)
    };
    let (mut given, mut marked) = (BTreeMap::new(), BTreeMap::new());
    for version in versions.iter().filter(|(block, _)| tests(block)) {
        // default: a version that cannot be read is not cut here, and the round is refused as it is given it.
        let Some(content) = work.content(&version.0, version.1).ok().flatten() else {
            continue;
        };
        let bound = beside.given.bound.content_bytes;
        let bound = flow
            .blocks
            .get(&version.0)
            .and_then(|block| block.given_bytes)
            // default: a block with no bound of its own uses the message bound.
            .map_or(bound, |own| bound.min(own.get()));
        let (shorter, added) = tool
            .push_preview(&content, bound)
            // default: other test results keep the usual per-output shortening.
            .unwrap_or_else(|| words.given_marked(&content));
        if *shorter != *content {
            given.insert(version.clone(), shorter);
            marked.insert(version.clone(), added);
        }
    }
    (given, marked)
}

/// What a project's declaration gives the rounds of its works, as one reading of it: a round takes the reading that is
/// current as it begins and keeps it to its end.
pub struct OfDeclaration {
    /// The project's declaration, `wf-agents.toml` on its main, which the system prompts and the permissions are made
    /// from.
    pub declaration: Declaration,
    /// What the engine puts into the texts its agents are sent: the settings they name, with their values, and the
    /// places it fills alike for every line.
    pub filling: system::Filling,
    /// What says whether the engine can use a declaration a work's change leaves; none where it was not told.
    pub judging: Option<crate::refresh::Judging>,
}

impl OfDeclaration {
    /// What these settings and the files beside the flows make of a declaration for the rounds.
    pub fn of(settings: &Settings, beside: &Beside, declaration: Declaration) -> OfDeclaration {
        let filling = system::filling(settings, beside, &declaration);
        OfDeclaration {
            declaration,
            filling,
            judging: None,
        }
    }
}

/// What one round is run with: the project's [`Of`] as it stood as the round began, holding the reading of its declaration
/// that was current then, whatever a refresh of the declaration gives after. Only [`Of::frozen`] makes one, and what a
/// round does with the declaration takes this type, so that a round cannot be run on the cells a refresh replaces: the
/// compiler refuses it.
pub(crate) struct Frozen(Of);

impl std::ops::Deref for Frozen {
    type Target = Of;

    fn deref(&self) -> &Of {
        &self.0
    }
}

/// What the rounds of the works of a project's items are run with.
pub struct Of {
    /// The project's settings as they are now, which a change of the settings replaces.
    project: Arc<Swap<Project>>,
    /// What is written beside the flows, which the form and the system prompts are made from.
    beside: Arc<Beside>,
    /// What the project's declaration gives the rounds, which a refresh of the declaration replaces.
    declared: Arc<Swap<OfDeclaration>>,
    /// The reference that holds the head of the project's main as its host last gave it, which a run that takes main
    /// in takes in. It is asked of the host each time, so that a name the settings give the clone for the repository on
    /// GitHub, which the host takes in place, is the name the rounds use.
    main: Arc<dyn Fn() -> String + Send + Sync>,
    /// The lock of the project's repository that its acts hold ([`crate::acts::Acts::repository`]), held while a
    /// worktree is named or taken away there.
    repository: Arc<tokio::sync::Mutex<()>>,
    /// The turns of the works' steps, which the lock step of the project takes too ([`crate::tools::Locking`]).
    turns: Arc<tools::Turns>,
}

impl Of {
    /// What the rounds of a project's works are run with, of these settings: the project's own, what is written beside
    /// the flows, its declaration, and the reference of its repository that holds main's head as its host last gave
    /// it.
    pub fn new(settings: &Settings, project: Project, beside: Beside, declaration: Declaration, main: String) -> Of {
        let declared = Swap::new(OfDeclaration::of(settings, &beside, declaration));
        Of::sharing(project, beside, declared, main)
    }

    /// As [`Of::new`], reading the declaration from a cell the project's refresh of the declaration replaces, and
    /// holding the reference of main as it was given.
    pub fn sharing(project: Project, beside: Beside, declared: Arc<Swap<OfDeclaration>>, main: String) -> Of {
        let repository = Arc::default();
        Of::following(
            Swap::new(project),
            beside,
            declared,
            Arc::new(move || main.clone()),
            repository,
        )
    }

    /// As [`Of::sharing`], reading the project from a cell the settings put in force replace, and the reference of main
    /// from what the host says it is now; and the lock of the project's repository that its acts hold.
    pub fn following(
        project: Arc<Swap<Project>>,
        beside: Beside,
        declared: Arc<Swap<OfDeclaration>>,
        main: Arc<dyn Fn() -> String + Send + Sync>,
        repository: Arc<tokio::sync::Mutex<()>>,
    ) -> Of {
        Of {
            project,
            beside: Arc::new(beside),
            declared,
            main,
            repository,
            turns: Arc::default(),
        }
    }

    /// The same, taking these turns of the works' steps, which the lock step of the project takes.
    pub(crate) fn taking_turns(self, turns: Arc<tools::Turns>) -> Of {
        Of { turns, ..self }
    }

    /// The project's settings as they are now.
    pub(crate) fn project(&self) -> Arc<Project> {
        self.project.get()
    }

    /// The reference that holds main's head as the host last gave it, under the name of the clone's remote as it is now.
    pub(crate) fn main(&self) -> String {
        (self.main)()
    }

    /// These rounds' project as it is now, with the reading of its declaration that is current held: what a round takes
    /// as it begins, so that it is run from its start to its end with one reading, whatever a refresh gives after.
    pub(crate) fn frozen(&self) -> Frozen {
        let main = self.main();
        Frozen(Of {
            project: Swap::pinned(self.project()),
            beside: self.beside.clone(),
            declared: Swap::pinned(self.declared()),
            main: Arc::new(move || main.clone()),
            repository: self.repository.clone(),
            turns: self.turns.clone(),
        })
    }

    /// What the declaration gives the rounds now.
    pub(crate) fn declared(&self) -> Arc<OfDeclaration> {
        self.declared.get()
    }

    /// What a new session of the cell's line begins with: its system prompt, which tells the line what `permissions`
    /// let it do and holds the project's files as the worktree at `dir` has them, or its form of return; or why it
    /// cannot be made. A round makes it as its session begins, and the policy makes it to say whether a session would
    /// begin with another one now.
    pub(crate) fn begins_with(
        &self,
        flow: &flow::Compiled,
        cell: &flow::CellSpec,
        permissions: &Permissions,
        dir: &Path,
        what: system::Begun,
    ) -> Result<String, String> {
        let line = (cell.line.as_deref()).ok_or_else(|| format!("the cell {} names no line", cell.id))?;
        match what {
            system::Begun::System => {
                let read = |path: &str| system::read_within(dir, path);
                let under = |path: &str| system::files_within(dir, path);
                let declared = self.declared();
                // A session keeps the line's common rules. Only the program launch
                // and the task for this attempt use the narrower cell authority.
                let shared = &flow.lines[line];
                let tests = shared.tests_only.then(|| tests_only::paths(&declared.declaration));
                let mut common = permissions.clone();
                common.reads_only = shared.reads_only;
                let your_line = common.told(
                    &self.beside.your_line,
                    shared.follows_main,
                    &declared.declaration.protected,
                    tests,
                    declared.declaration.expected(),
                );
                system::of_line(
                    &self.beside,
                    &declared.declaration,
                    &declared.filling,
                    flow,
                    cell,
                    &your_line,
                    read,
                    under,
                )
            }
            system::Begun::Form => flow::form::form(flow, &self.beside, line),
        }
    }
}

/// A round of a line that changes only the project's tests, from the time it holds its work's turn to the restore at
/// its end.
struct Testing {
    /// The commit the round began on.
    began: Option<String>,
    _turn: tokio::sync::OwnedMutexGuard<()>,
    /// What came of taking back what it changed outside the tests, once that was tried.
    restored: Option<Result<Option<restoring::Made>, restoring::Unmade>>,
}

/// What came of running a round's program.
enum Carried {
    /// It came back with this, boxed: a return holds what the branch held new and what it read of it, which a failure
    /// does not.
    Came(Box<Came>, Spent),
    /// It failed, for this reason, of this kind of cause, with what its stream said of the service's errors, having
    /// taken this, as the result it printed says, or nothing where it printed none.
    Failed(String, Failure, program::Fields, Spent),
    /// It was stopped while its program ran, having taken this, as its stream says it ([`cli::Stream::what_it_took`]).
    Stopped(Spent),
}

impl Agents {
    /// The agents of these settings, run with the program they name in use of those the engine's binary registers
    /// ([`Settings::in_use`]), with this data directory, which is an absolute path, the installation's id, what the
    /// rounds of each project's works are run with, by the project's name, and what keeps the tokens of the accounts
    /// they run under.
    pub fn new(
        settings: Settings,
        programs: Programs,
        data: PathBuf,
        installation: Uuid,
        projects: BTreeMap<String, Result<Of, String>>,
        tokens: Arc<dyn Tokens>,
    ) -> Self {
        Self::with_clock(
            settings,
            programs,
            data,
            installation,
            projects,
            tokens,
            Arc::new(SystemClock),
        )
    }

    /// The agents as [`Agents::new`] gives them, reading the time by this clock.
    pub fn with_clock(
        settings: Settings,
        programs: Programs,
        data: PathBuf,
        installation: Uuid,
        projects: BTreeMap<String, Result<Of, String>>,
        tokens: Arc<dyn Tokens>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        // The words are beside the flows, the same for every project: those of any project that is carried. A held
        // project runs no program.
        // default: a project whose settings do not read is passed over, and the program's words are taken from any
        // other that is carried.
        let program = (projects.values().find_map(|of| of.as_ref().ok())).map(|of| of.beside.cost.program.clone());
        Agents {
            inner: Arc::new(Inner {
                settings: Swap::new(settings),
                programs,
                data,
                installation,
                engine: crate::programs::engine().to_vec(),
                temp: std::env::temp_dir(),
                executable: (std::env::current_exe())
                    .map(|path| path.to_string_lossy().into_owned())
                    // default: where the system cannot say the engine's program, the hook's command fails and denies,
                    // saying it could not check the command, so that nothing runs unchecked.
                    .unwrap_or_default(),
                // default: the program's words are taken from any project that is carried, and where none is carried no
                // round runs, so the empty words are never used.
                program: program.unwrap_or_default(),
                projects: Swap::new(shared(projects)),
                held: Held::new(),
                clock,
                in_work: std::sync::Mutex::new(BTreeMap::new()),
                forks: std::sync::Mutex::new(BTreeMap::new()),
                said: std::sync::Mutex::new(BTreeMap::new()),
                cancelled: std::sync::Mutex::new(BTreeSet::new()),
                ended_by_hand: std::sync::Mutex::new(BTreeSet::new()),
                tokens,
            }),
        }
    }
}

/// The projects' carriers as the agents hold them: each shared, so that a round holds its project's as it begins.
fn shared(projects: BTreeMap<String, Result<Of, String>>) -> crate::projects::Table<Of> {
    (projects.into_iter())
        .map(|(name, of)| (name, of.map(Arc::new)))
        .collect()
}

impl Agents {
    /// Puts these settings in force: the agents' rounds, pings and forks that begin from now take what they give. A
    /// round under way goes on with what it took as it began. The projects the settings name that are to be added
    /// are given in `added`, each by its name, those no longer named in `removed`.
    pub fn put_in_force(
        &self,
        settings: Settings,
        added: BTreeMap<String, Result<Of, String>>,
        removed: &BTreeSet<String>,
    ) {
        let mut projects = (*self.inner.projects.get()).clone();
        projects.retain(|name, _| !removed.contains(name));
        projects.extend(shared(added));
        self.inner.projects.set(projects);
        self.inner.settings.set(settings);
    }

    /// The settings in force now.
    pub fn settings(&self) -> Arc<Settings> {
        self.inner.settings.get()
    }

    /// The project as the rounds of its works take it now; none where no project of the name is carried.
    pub(crate) fn project_of_rounds(&self, name: &str) -> Option<Arc<Project>> {
        let projects = self.inner.projects.get();
        let held = projects.get(name)?;
        // default: a project carried with the error that kept its rounds from being set up has none; none says so.
        held.as_ref().ok().map(|of| of.project())
    }
}

impl Rounds for Agents {
    fn give(&self, round: Round, reply: RoundReply) {
        acts::prune(&self.inner.held, &round);
        // A work given a round again was reopened.
        self.inner.cancelled_works().remove(&round.work);
        let key = (round.work, round.run, round.number);
        let teller = reply.teller();
        let Some(mut stop) = self.inner.held.hold(key, reply) else {
            return;
        };
        (self.inner.said.lock().expect("the tellings' lock")).insert(key, Arc::default());
        let inner = self.inner.clone();
        tokio::spawn(within_the_settings_in_force_now(inner.settings.clone(), async move {
            let mut testing = None;
            let carried = inner.carry(&round, &teller, &mut stop, &mut testing).await;
            // What the owner said that the round's hook gave it is said before the round's end, so that the round
            // consumes it and its session is not given it again.
            inner.heard(&round, &teller).await;
            // A round that ended without being read, as one that failed or was stopped, has not taken back what it
            // changed outside the tests yet.
            if let Some(testing) = testing.as_mut()
                && testing.restored.is_none()
                && !inner.was_cancelled(round.work)
            {
                let began = testing.began.as_deref();
                testing.restored = Some(inner.restore_after(&round, began, &teller).await);
            }
            let unmade = match testing.as_mut().and_then(|testing| testing.restored.take()) {
                Some(Err(unmade)) => Some(unmade),
                // default: a round of another line, or one with nothing left to take back, has nothing to say.
                _ => None,
            };
            // The lock step is told while the round still holds the work's turn, so that none runs between.
            // default: a project that cannot be read has no lock step to tell, and the records keep the restore owed.
            if let (Some(unmade), Ok(of)) = (&unmade, inner.of(&round.item)) {
                of.turns.owes(round.work, Some(unmade.files.clone()));
            }
            drop(testing);
            let paused = &round.flow.waits.paused;
            let owed = unmade.as_ref().map(|unmade| unmade.said(paused));
            // A round that failed for this alone says it once.
            let with_owed = |why: String| match &owed {
                Some(owed) if *owed != why => format!("{why}{}{owed}", paused.between),
                _ => why,
            };
            match carried {
                Ok(Carried::Came(came, spent)) => {
                    let Some(reply) = inner.held.take(key) else {
                        return;
                    };
                    let over = inner.to_wait(&round, &spent);
                    match over
                        .into_iter()
                        .chain(owed.clone())
                        .reduce(|first, then| format!("{first}{}{then}", paused.between))
                    {
                        Some(why) => reply.ended_and_paused(*came, spent, why),
                        None => reply.ended(*came, spent),
                    }
                }
                Ok(Carried::Stopped(spent)) => {
                    if let Some(reply) = inner.held.take(key) {
                        inner.end_stopped(&round, reply, spent, owed);
                    }
                }
                Ok(Carried::Failed(why, failure, said, spent)) => match inner.held.fail(key) {
                    // Where the round took the work over its budget, the work is paused for that whatever the kind.
                    Some(Failing::Fail(reply)) => {
                        // Told by what the program reported where the round was carried, as its kind is.
                        let resets = (failure == Failure::UsageLimit)
                            .then_some(said.resets)
                            .flatten()
                            .map(work::Time);
                        // A restore that could not be made is part of why the round failed, and the work waits for it
                        // whatever the kind of the failure.
                        let why = with_owed(why);
                        match inner.to_wait(&round, &spent) {
                            Some(over) => {
                                // The two reasons are joined in the project's words, as two reasons to wait are, the
                                // failure with its cause after a colon.
                                let pause = inner.failed_and_over(&round, &why, &over);
                                reply.failed_and_paused(failure, resets, why, spent, pause);
                            }
                            None => match owed.clone() {
                                Some(owed) => reply.failed_and_paused(failure, resets, why, spent, owed),
                                None => reply.failed_as(failure, resets, None, why, spent),
                            },
                        }
                    }
                    Some(Failing::End(reply)) => inner.end_stopped(&round, reply, spent, owed),
                    None => {}
                },
                // What a round took whose carrying failed, which may have been after its program ran, is not known.
                Err(why) => match inner.held.fail(key) {
                    Some(Failing::Fail(reply)) => reply.failed(with_owed(why), Spent::not_known()),
                    Some(Failing::End(reply)) => inner.end_stopped(&round, reply, Spent::not_known(), owed),
                    None => {}
                },
            }
        }));
    }

    fn stop(&self, round: Round, reply: RoundReply) {
        acts::prune(&self.inner.held, &round);
        if round.kept.records.cancelled().is_some() {
            self.inner.cancelled_works().insert(round.work);
        }
        let key = (round.work, round.run, round.number);
        // Kept before the carrying is told to stop, which reads it as it answers.
        if round.kept.end_asked_of(round.run, round.number).is_some() {
            self.inner.ended_by_hand().insert(key);
        }
        if let Some((reply, here)) = self.inner.held.stopped(key, reply) {
            // Nothing here carries the round out; a program a process of the engine that ended left running for it
            // is stopped before the round ends, which takes what its last try took, as its stream kept it says: the
            // try that process left, its calls and compactions told as any try's, or, for a round given here whose
            // carrying has ended and told them, that try's spend alone.
            let group = self.inner.kept(&round).with_extension("pgid");
            let dir = git::place(&self.inner.data, &git::tag(&self.inner.installation), round.work).dir;
            let inner = self.inner.clone();
            tokio::spawn(async move {
                let left = process::stop_left(&group, &dir).await;
                let teller = reply.teller();
                let spent = inner.left_spent(&round, (!here).then_some(&teller)).await;
                // What the hook gave a try a process that ended left is the round's, as for a round given again; a
                // round given here had it said as its carrying ended.
                if !here {
                    inner.hook_gave(&round, &teller).await;
                    inner.restore_stopped(&round, &teller).await;
                }
                match left {
                    Ok(()) => inner.end_stopped(&round, reply, spent, None),
                    Err(why) => reply.failed(why, spent),
                }
            });
        }
    }

    fn tell(&self, round: Round, told: Telling) {
        let inner = self.inner.clone();
        tokio::spawn(async move { inner.tell(&round, told).await });
    }

    fn told(&self, work: WorkNumber, run: RunId, round: usize) -> Result<Told, String> {
        kept::told(
            &self.inner.data,
            work,
            run,
            round,
            &self.inner.program,
            self.inner.programs.registered(),
        )
    }

    fn system(&self, work: WorkNumber, line: &str, number: u32) -> Result<Option<String>, String> {
        let session = session::session(self.inner.installation, work, line, number);
        let at = system::kept_at(&self.inner.data, session, system::Begun::System);
        match std::fs::read_to_string(&at) {
            Ok(system) => Ok(Some(system)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!(
                "{}: {e}",
                // default: a path not under the data directory is shown whole in the message.
                at.strip_prefix(&self.inner.data).unwrap_or(&at).display()
            )),
        }
    }

    fn doing(&self, work: WorkNumber, run: RunId, round: usize, from: Mark) -> Result<Doings, String> {
        kept::doing(
            &self.inner.data,
            work,
            run,
            round,
            from,
            &self.inner.program,
            self.inner.programs.registered(),
        )
    }

    fn policy(&self) -> Option<Policy> {
        let mut policy = self.inner.settings.get().policy(&self.inner.programs);
        let inner = self.inner.clone();
        let changed = move |flow: &flow::Compiled, work, item: &store::Item, cell: &flow::CellSpec, session| {
            inner.changed(flow, work, item, cell, session)
        };
        policy.changed = Some(Box::new(changed));
        Some(policy)
    }

    fn fork(
        &self,
        fork: Fork,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Forked, ForkFailed>> + Send + '_>> {
        // Whoever asks cuts the fork by giving the request up ([`Fork::cut`]), and it ends having taken what its stream says.
        Box::pin(async move { self.inner.fork(&fork).await })
    }

    fn preview(
        &self,
        fork: Fork,
        reports: driver::prices::ForkPrices,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<ForkPreview, ForkFailed>> + Send + '_>> {
        Box::pin(async move { self.inner.preview(&fork, &reports).await })
    }

    fn fork_left(&self, left: ForkLeft) -> std::pin::Pin<Box<dyn std::future::Future<Output = Took> + Send + '_>> {
        Box::pin(async move { self.inner.fork_spent(&left).await })
    }

    fn recover_fork(
        &self,
        left: ForkLeft,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = service::ForkRecovery> + Send + '_>> {
        Box::pin(async move {
            if let Some(recovered) = self.inner.recover_tree_trial(&left).await {
                return recovered;
            }
            service::ForkRecovery {
                took: self.inner.fork_spent(&left).await,
                reading: None,
                on: self.inner.fork_ran_as(&left).await,
            }
        })
    }

    fn trial_answer<'a>(
        &'a self,
        reading: &'a work::fork_tree::Reading,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String, ForkFailed>> + Send + 'a>> {
        Box::pin(async move { self.inner.saved_trial_answer(reading).await })
    }

    fn ping(&self, ping: Ping, reply: PingReply) {
        let inner = self.inner.clone();
        tokio::spawn(async move {
            let mut usage = Vec::new();
            let mut left_running = 0;
            let mut started = None;
            let pinged = inner.ping(&ping, &mut usage, &mut left_running, &mut started).await;
            // Said before the ping's end, under the account the ping was handed out with.
            if let Some(account) = ping.account.as_ref() {
                reply.usage_observed(account, usage);
            }
            if left_running > 0 {
                reply.left_behind(left_running);
            }
            match pinged {
                Ok(spent) => reply.ended(spent, started),
                Err((why, spent)) => reply.failed(why, spent, started),
            }
        });
    }
}

tokio::task_local! {
    /// The settings an agents' round began with, which every read of the settings inside the round takes, so that settings
    /// put in force while the round runs change nothing it reads.
    static ROUND_SETTINGS: Arc<Settings>;
}

/// The work of a round, to be run as a task: its reads of the settings take those in force as this is called, which is
/// as the round is given, and not as the task is first run.
fn within_the_settings_in_force_now<F: std::future::Future>(
    settings: Arc<Swap<Settings>>,
    work: F,
) -> tokio::task::futures::TaskLocalFuture<Arc<Settings>, F> {
    ROUND_SETTINGS.scope(settings.get(), work)
}

impl Inner {
    /// The settings a read takes: inside a round, those the round began with; elsewhere, those in force now.
    fn settings_now(&self) -> Arc<Settings> {
        ROUND_SETTINGS
            .try_with(Arc::clone)
            // default: a read outside a round, as a ping's or a fork's, takes the settings in force now.
            .unwrap_or_else(|_| self.settings.get())
    }

    fn observe_usage(&self, observations: &mut Vec<(Time, driver::Said)>, said: &driver::Said) {
        // default: without the clock there is no valid time for the observation.
        if let Ok(at) = self.clock.now() {
            observations.push((at, said.clone()));
        }
    }

    /// What the rounds of the works of this item's project are run with, as it stands now; or why the item has none:
    /// the project is held, or the settings do not name it ([`crate::projects::of`]).
    fn of(&self, item: &store::Item) -> Result<Arc<Of>, String> {
        crate::projects::of(&self.projects.get(), item)
    }

    /// The agents' program of this name, which a call runs with, with its table of the settings: the program of the
    /// account the call runs under. Why not, in words, where the binary registers no program of the name, or the
    /// settings give it no table.
    fn using(&self, name: &str) -> Result<Using, String> {
        let program = (self.programs.registered().get(name).cloned())
            .ok_or_else(|| format!("the engine's binary registers no agents' program named {name}"))?;
        let settings = self.settings_now();
        let table = (settings.program_named(name))
            .ok_or_else(|| format!("agents.programs.{name}: the settings give the program no table"))?;
        Ok(Using {
            program,
            command: table.command.clone(),
            warm_minutes: table.warm_minutes,
        })
    }

    /// What the tokens of each model cost, as the work's own reports tell them ([`driver::prices::learned_all`]), in
    /// the shape the service of the program of a stream prices them, by the program and the name of the model its
    /// program gives it.
    fn learned(&self, flow: &flow::Compiled, work: &Work, program: &dyn Program) -> BTreeMap<Priced, Prices> {
        if let Some(given) = self.given_prices(program) {
            return given;
        }
        let model_of =
            |program: &str, model: &str| crate::settings::model_id(self.programs.registered(), program, model);
        driver::prices::learned_all(flow, work, &model_of, &crate::settings::shape(program.price_shape()))
    }

    /// Prices only the fork calls whose streams need a price, at completion or recovery.
    fn fork_prices(
        &self,
        program: &dyn Program,
        reports: &driver::prices::ForkPrices,
        stream: &cli::Stream,
    ) -> BTreeMap<Priced, Prices> {
        // default: a program that reports costs needs learned prices only for calls it left without a reported cost.
        self.given_prices(program).unwrap_or_else(|| {
            reports.learned_for(
                program.name(),
                stream.models_without_reported_cost(),
                &crate::settings::shape(program.price_shape()),
            )
        })
    }

    /// The prices of each model of a program that reports no cost, which has no reports to learn from, as its own table
    /// in the settings gives them, which settings that were read give every level's model: a try another program ran,
    /// read once the one in use is another, is priced at its own program's. None for a program that reports its cost;
    /// none priced where the settings have no table of the program, its calls' cost then not known.
    fn given_prices(&self, program: &dyn Program) -> Option<BTreeMap<Priced, Prices>> {
        (!program.reports_cost()).then(|| {
            let settings = self.settings_now();
            (settings.agents.programs.get(program.name()).into_iter())
                .flat_map(|table| table.prices.iter())
                .map(|(model, prices)| {
                    (
                        (program.name().to_string(), program.model_of(model).to_string()),
                        prices.prices(),
                    )
                })
                .collect()
        })
    }

    /// The command of each agents' program the settings name, every one of which an agent is refused.
    fn commands(&self) -> Vec<String> {
        (self.settings_now().agents.programs.values())
            .map(|program| program.command.clone())
            .collect()
    }

    /// The work's own temporary directory ([`tools::work_dir`]).
    fn work_temp(&self, work: WorkNumber) -> PathBuf {
        tools::work_dir(&self.temp, &git::tag(&self.installation), work)
    }

    /// The work's own temporary directory, made where it is not there, so that a program can be started with it.
    async fn made_temp(&self, work: WorkNumber) -> Result<PathBuf, String> {
        let dir = self.work_temp(work);
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(dir)
    }

    /// What the program is let run for a round of the cell, of the project, in the work.
    fn permissions(&self, of: &Of, cell: &flow::CellSpec, worktree: &Path, work: WorkNumber) -> Permissions {
        let refused = permissions::refused_commands(&of.beside, &of.declared().declaration, &self.commands());
        let temp = self.work_temp(work);
        Permissions::of(cell.reads_only, &of.beside.allowed.may, worktree, &temp, &refused)
    }

    /// What the hook before a use of a tool refuses a round of a line of the project, and says.
    fn guard(&self, of: &Of, reads_only: bool) -> Guard {
        permissions::guard(
            &of.beside,
            &of.declared().declaration,
            &self.commands(),
            reads_only,
            &self.executable,
        )
    }

    /// Whether the line of the cell, in the work, for the item, would begin a new session of it with another system
    /// prompt or form of return now than its session of this number began with, or with one that cannot be made
    /// ([`system::changed`]). No where the round would fail before either is made, saying why: where the item has no
    /// project of the settings, or the work has no worktree, which the cell that starts the work makes.
    fn changed(
        &self,
        flow: &flow::Compiled,
        work: WorkNumber,
        item: &store::Item,
        cell: &flow::CellSpec,
        number: u32,
    ) -> bool {
        let Some(line) = cell.line.as_deref() else {
            return false;
        };
        // default: a line, project or worktree that does not exist gives "no" because the round then fails with the
        // reason in `carry`, as the doc says.
        let Ok(of) = self.of(item) else {
            return false;
        };
        let place = git::place(&self.data, &git::tag(&self.installation), work);
        // default: a line, project or worktree that does not exist gives "no" because the round then fails with the
        // reason in `carry`, as the doc says.
        let Ok(dir) = git::worktree(&place) else {
            return false;
        };
        let permissions = self.permissions(&of, cell, &dir, work);
        let session = session::session(self.installation, work, line, number);
        system::changed(&self.data, session, |what| {
            of.begins_with(flow, cell, &permissions, &dir, what)
        })
    }

    /// Runs the round's program, and gives what came back and what it took; or that the round failed, why, of what
    /// kind and what it took; or, where it could not be run for a cause before its program, only why.
    async fn carry(
        &self,
        round: &Round,
        teller: &Teller,
        stop: &mut Stop,
        testing: &mut Option<Testing>,
    ) -> Result<Carried, String> {
        let (flow, work) = (&*round.flow, &*round.kept);
        let place = git::place(&self.data, &git::tag(&self.installation), round.work);
        let base = self.kept(round);
        let group = base.with_extension("pgid");
        // A program a process of the engine that ended left running for the round is stopped before anything that can
        // end the round here, so that a round that now fails, as for a level the settings no longer have, leaves no
        // program running unseen.
        process::stop_left(&group, &place.dir).await?;
        let line = (round.cell.line.as_deref()).ok_or_else(|| format!("the cell {} names no line", round.cell.id))?;
        let anew_at_limit = flow.lines.get(line).is_some_and(|l| l.anew_at_limit);
        // The agents' program of the account the round runs under, which every try of it runs with. With no account, no
        // program is known and none is needed: the round fails as a command line that cannot run, in the words beside
        // the flows that say no account is in use, nothing run.
        let Some(program) = program_of(round.account.as_ref()) else {
            let of = self.of(&round.item)?.frozen();
            return Ok(Carried::Failed(
                of.beside.cost.check.no_account.clone(),
                Failure::CannotRun,
                program::Fields::default(),
                Spent::NOTHING,
            ));
        };
        let using = self.using(program)?;
        // A round given again after the process of the engine that gave it ended while a try of it ran goes on from
        // that try, where its program said it began, reached the service or printed its result: what the try kept of
        // its stream says what came of it. It is read before anything that can end the round here, so that what the try
        // took is the round's however it ends. Nothing is taken in or read of the branch for it as it begins: what that
        // try committed is the round's, read as it ends.
        let left = self.left(round, Some(teller)).await?;
        // The project of the work's item, whose repository and declaration the round is run with: the reading of the
        // declaration current as the round begins, which it keeps to its end.
        let frozen = match self.of(&round.item) {
            Ok(of) => of.frozen(),
            Err(why) => return failed_before(left, why),
        };
        let of = &frozen;
        // A round given anew runs on what the settings give its item's level and its cell, and is given the token of
        // the account it was handed out with, which every try of it is given, taken before anything changes the
        // worktree or the branch: one that cannot be given, as with no account in use, fails the round as a command line
        // that cannot run, nothing changed and nothing sent, in the words of what keeps the tokens or beside the flows.
        // A try left by an engine that ended goes on with neither: it ran on what it recorded, and its return is read
        // from what it kept, so a level the settings no longer have does not fail its round.
        let begun = match left {
            Some(left) => Begun::Left(Box::new(left)),
            None => {
                let profile = account::profile(&self.data);
                let on = self.settings_now().ran_on(
                    using.program.name(),
                    round.item.level.as_deref(),
                    &round.cell,
                    &profile,
                    account::named(round.account.as_ref()),
                )?;
                match account::credential_of(&self.tokens, round.account.as_ref(), &of.beside.cost.check.no_account)
                    .await
                {
                    Ok(credential) => {
                        // The try records the directory it ran with: the engine's, or the account's login directory.
                        let directory = credential.directory(&profile).to_string_lossy().into_owned();
                        let on = RanOn {
                            directory: Some(directory),
                            ..on
                        };
                        Begun::Anew(credential, on)
                    }
                    Err(why) => {
                        return Ok(Carried::Failed(
                            why,
                            Failure::CannotRun,
                            program::Fields::default(),
                            Spent::NOTHING,
                        ));
                    }
                }
            }
        };
        let dir = match git::worktree(&place) {
            Ok(dir) => dir,
            Err(why) => return failed_before(begun.left(), why),
        };
        // What a testing round of the work changed outside the tests and the engine has not taken back is taken back
        // before this round's program starts, unless the round only replies to the owner. A round that changes only
        // tests holds the work's turn from before the head it begins on is read until it has taken back its own.
        let owes = !work::restores::owed(work).is_empty() && !engine::replies_only(flow, work, round.run);
        let mut turn = None;
        if round.cell.tests_only || owes {
            let of_work = of.turns.of(round.work);
            turn = tokio::select! {
                held = of_work.lock_owned() => Some(held),
                () = stop.told() => {
                    // default: a round with no try left has taken nothing.
                    let spent = begun.left().map_or(Spent::NOTHING, spent_of);
                    return Ok(Carried::Stopped(spent));
                }
            };
        }
        // What is made here, which the records this round was handed out with do not hold, for the round to be told.
        let mut settled = Vec::new();
        if owes {
            let project = of.project();
            let main = of.main();
            let declared = of.declared();
            let restoring = restoring::Restoring {
                project: &project,
                place: &place,
                main: &main,
                tests: tests_only::paths(&declared.declaration),
                whose: Whose {
                    item: round.item.number,
                    work: round.work,
                },
                teller,
            };
            match restoring.settle_owed(work).await {
                Ok(made) => settled = made,
                Err(unmade) => {
                    of.turns.owes(round.work, Some(unmade.files.clone()));
                    return failed_before(begun.left(), unmade.said(&flow.waits.paused)).or_else(|why| {
                        Ok(Carried::Failed(
                            why,
                            Failure::Other,
                            program::Fields::default(),
                            Spent::NOTHING,
                        ))
                    });
                }
            }
            of.turns.owes(round.work, None);
        }
        // A round begun anew of a cell that takes main in takes it into the work's branch, at the first round of a run
        // that was not entered for the results of calls ([`Inner::caught_up`]);
        // one of a cell on a line that follows main has the work's directory moved to the head of main the run is to
        // see instead, with no merge, the work having no branch ([`follows`]). A try an engine that ended left goes on
        // as it stood.
        let with_main = WithMain::of(&round.cell);
        let anew = matches!(begun, Begun::Anew(..));
        let (main, refused_now) = match with_main == WithMain::TakesIn && anew {
            true => match self.caught_up(round, &place, of).await? {
                Some((caught, refused_now)) => (Some(caught), refused_now),
                None => (None, false),
            },
            false => (None, false),
        };
        if let Some(CaughtUp {
            outcome: catch_up::Outcome::Conflict { main, files },
            ..
        }) = &main
        {
            teller.main_conflicted(main.clone(), files.clone());
        }
        let moved = match with_main == WithMain::Follows && anew {
            true => match follows::follow(&of.project(), &place, (flow, work, round.run)).await {
                Ok(moved) => moved,
                Err(why) => {
                    // No program has run: the round took nothing.
                    return Ok(Carried::Failed(
                        format!("the work's directory could not be moved to the head of main: {why}"),
                        Failure::Other,
                        program::Fields::default(),
                        Spent::NOTHING,
                    ));
                }
            },
            false => false,
        };
        // The branch may have new data where the round took main in, which only the run's first round does: a later
        // round of the run would find what an earlier one committed, which is that run's. The directory of a work that
        // follows main has them where it was moved, the configuration refused just before the move.
        let declared = of.declared();
        let read_with = branch::Reading {
            tree: declared.declaration.tree.clone(),
            main: of.main(),
            paths: crate::reasons::Paths {
                expected: declared.declaration.expected().to_vec(),
                protected: declared.declaration.protected.paths.clone(),
                temporary: declared.declaration.protected.temporary.clone(),
                texts: crate::sent_texts::Texts::of(&declared.declaration.protected, &of.beside.asks),
                ask: Some(of.beside.asks.protected.clone()),
            },
            identity: of.project().identity.clone(),
        };
        let mut looking = branch::Looking::of(flow, work, read_with.clone(), Some(round.run));
        let read_now = (main.is_some() && round.number == 1) || moved;
        if read_now
            && let Err(why) = read_at_the_start(&of.project(), &place, &mut looking, refused_now || moved, teller).await
        {
            // No program has run: the round took nothing.
            return Ok(Carried::Failed(
                format!("the work's branch could not be read: {why}"),
                Failure::Other,
                program::Fields::default(),
                Spent::NOTHING,
            ));
        }
        // The commit of the branch a round of a line that changes only the project's tests begins on is kept with the
        // work before its program is started, so that what other cells committed meanwhile is none of the round's.
        let round_start = match round.cell.tests_only {
            true => {
                let at = (work, round.run, round.number);
                let anew = matches!(begun, Begun::Anew(..));
                match kept_start(&place, at, anew, teller).await {
                    Ok(kept) => kept,
                    Err(why) => {
                        // No program has run: the round took nothing.
                        return Ok(Carried::Failed(
                            format!("the commit the round begins on could not be kept: {why}"),
                            Failure::Other,
                            program::Fields::default(),
                            Spent::NOTHING,
                        ));
                    }
                }
            }
            false => None,
        };
        if round.cell.tests_only
            && let Some(turn) = turn.take()
        {
            of.turns.carries(round.work, round.run, round.number);
            *testing = Some(Testing {
                began: round_start,
                _turn: turn,
                restored: None,
            });
        }
        drop(turn);
        if let Some(parent) = base.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let permissions = self.permissions(of, &round.cell, &dir, round.work);
        // One program at a time in a line's session: a keep-warm ping of the line under way ends first, so that what its
        // session holds and cost is worked out with the ping in.
        let lock = self.lock(round.work, line);
        let _one = lock.lock().await;
        let InSession { number, mut begin } = cli::in_session(flow, work, line, round.run, round.number);
        let session = session::session(self.installation, round.work, line, number);
        // The system prompt and the form of return are the session's: made from the worktree and the flow as it begins,
        // and kept, so that every try of every round of it is given those it began with.
        let begun_with = || -> Result<(String, String), String> {
            let of_session = |what: system::Begun| {
                let made = || of.begins_with(flow, &round.cell, &permissions, &dir, what);
                system::of_session(&system::kept_at(&self.data, session, what), made)
            };
            Ok((of_session(system::Begun::System)?, of_session(system::Begun::Form)?))
        };
        let compacted = base.with_extension("compacted");
        // Where a hook of a program whose stream tells no call appends a line for each call, which the stream takes in.
        let calls = base.with_extension("calls");
        // The session the program lost is begun again under its id, and that is recorded once for the round.
        let recorded = lost_in(work, line, round);
        let (status, stream, stderr, compactions) = match begun {
            // The try the engine that ended left, read as of a try that ended by itself, but for how its program ended,
            // which no process of the engine saw ([`Inner::left`]). Nothing is given the session again.
            Begun::Left(left) => {
                let left = *left;
                (None, left.stream, String::new(), left.compactions)
            }
            Begun::Anew(credential, on) => {
                // Gather the inputs of either start. A session the program lost must still be able to begin anew.
                let (written_work, written_item) = (round.work.to_string(), round.item.number.to_string());
                let about = context::For {
                    work: &written_work,
                    item: &written_item,
                    title: &round.item.title,
                };
                // What changed in the branch's data, which git compares, from each earlier version to the latest: the
                // files of the design tree, and the command that shows what the work itself changed; and the command
                // that shows the whole change of the work's head.
                let project = of.project();
                let at = (&*project, &place);
                // What the round may be given, so that nothing is worked out below that neither entry reads.
                let compared = branch::compared(flow);
                let needs = context::needs(flow, work, round.run, round.number, &compared);
                let command = of.beside.given.command.as_str();
                let looked = branch::changes(
                    (flow, work),
                    (round.run, round.number),
                    at,
                    (&read_with, command),
                    &needs.since,
                );
                let looked = looked.await?;
                // The task as the message sends it, each setting it names with its value beside it; and a result of the
                // tool `query` longer than its file says a message gives, cut as the tool cuts it, the work holding
                // it whole and a file in the temporary directory, which the program is let read, holding it whole for
                // the agent of this round alone; and the version each call of `version` gave, as a message gives a
                // version.
                let files = tools::files_dir(&self.temp, &git::tag(&self.installation), round.work);
                let root = tools::works_dir(&self.temp, &git::tag(&self.installation));
                tools::sweep(&root, std::time::SystemTime::now()).await;
                let results = calls_given(flow, &of.beside, work, &needs, &files).await?;
                let told = main.as_ref().and_then(CaughtUp::told);
                // What the round is given in place of the names a block's lines write, where they name entries of the
                // design tree: the entries whole, as the tree's latest version has them.
                let mut given_as = entries_given(flow, work, round.run, round.number, &round.cell, &dir, of).await?;
                // And in place of each version of what the CI found of the tests, that with what each test said cut,
                // and where each cut put what it added.
                let (cut, added) = results_given(flow, work, &round.cell, &of.beside, &needs.versions);
                given_as.extend(cut);
                // And after each version new to the cell that names an item, the item whole, as the loop worked it out
                // as it handed the round out.
                context::with_items(work, &mut given_as, &round.named_items);
                let declared = of.declared();
                let carried = context::Carried {
                    project_notice: round
                        .project_notice
                        .as_ref()
                        .map(|(revision, body)| (*revision, body.as_str())),
                    about,
                    main: told.as_ref(),
                    compared: &compared,
                    changes: &looked.changes,
                    against: &looked.against,
                    given_as: &given_as,
                    added: &added,
                    named: &declared.filling.named,
                    results: &results,
                };
                // What the owner says to the round while it runs waits beside it, for the hook after the next use of a
                // tool.
                let words = words(&base);
                // What the engine took back after an earlier round of the line that no send-back tells: of one that
                // returned nothing, or made since this round was handed out.
                let fault = &of.beside.sent_back.faults.not_a_test_restored;
                let taken_back = taken_back(flow, work, line, fault, &settled);
                let reminder = of.beside.after_compaction(&round.cell.tools);
                let mut tried = false;
                loop {
                    // Build just this try's message. A refused resume changes the next try to a fresh entry.
                    let entered = context::enter(
                        flow,
                        &of.beside,
                        work,
                        round.run,
                        round.number,
                        &carried,
                        begin == Begin::New,
                    )?;
                    // The round takes what its last try took, so it counts that try's compactions alone: an earlier
                    // try's, or a try's before the engine stopped, are not its.
                    cleared(&compacted).await?;
                    cleared(&calls).await?;
                    let (n, told_at, stream_at) = attempt(&base).await?;
                    // What the try runs on is said before its message is written, which makes the try one that was
                    // kept, and what its message fills, before the program is given it. Both are kept beside the try
                    // first, so that what the loop has not recorded when its process ends is told from there.
                    let kept_entered = Entered {
                        on: on.clone(),
                        fills: entered.fills.clone(),
                    };
                    keep_entered(&kept::entered_at(&base, n), &kept_entered).await?;
                    teller.ran_on(n, on.clone());
                    teller.filled(n, entered.fills.clone());
                    let told = &match taken_back.is_empty() {
                        true => entered.text.clone(),
                        false => format!("{}\n\n{}", entered.text, taken_back.join("\n")),
                    };
                    keep_told(&base, n, &told_at, told).await?;
                    let (system, form) = begun_with()?;
                    let before = before_messages(&on, account::named(round.account.as_ref()), &system, &form);
                    let id = self.session_id(&using, work, line, cli::on_line(flow, work, line), number, session);
                    let start = using.program.round(&RoundStart {
                        model: &on.model,
                        effort: on.effort.as_deref(),
                        system: &system,
                        form: &form,
                        permissions: &permissions,
                        guard: &self.guard(of, round.cell.reads_only),
                        hooks: &cli::hooks(&compacted, &words, &calls, &reminder),
                        dir: &own_files(&base, &n.to_string()),
                        compact_at: self.compact_at(using.program.as_ref(), anew_at_limit, &on.level)?,
                        session: id.as_deref(),
                        begin,
                        message: told,
                    });
                    write_files(&start.files).await?;
                    let temp = self.made_temp(round.work).await?;
                    let command = self.started(
                        Purpose::Round(&using.command),
                        &using,
                        &start,
                        &dir,
                        of,
                        &credential,
                        &temp,
                        &commit_lines::environment(
                            &self.data,
                            &of.project().commits,
                            &of.project().identity.get(),
                            Whose {
                                item: round.item.number,
                                work: round.work,
                            },
                        ),
                    );
                    // The stream is kept as it comes, so that what the agent is doing can be read while it does it.
                    let mut kept = Keeping::to(&stream_at, &using.program, Some(&calls))?;
                    // A call the program reports no cost of is priced at what its earlier reports of the work's calls
                    // on the model tell.
                    kept.stream.learned = self.learned(&round.flow, &round.kept, using.program.as_ref());
                    let given = told.chars().count() as u64;
                    let (enough, got_enough) = oneshot::channel();
                    let mut enough = Some(enough);
                    let mut told_answered = false;
                    let mut asks = UsageAsks::default();
                    // Nothing is told of the calls until the first: a try follows another only where the program
                    // refused the session and printed no call (`Stream::refused`), so there are no figures of an
                    // earlier try to be shown over.
                    let mut told_going = Going::default();
                    // When the program first reported an error it has not gone on from.
                    let mut erring = None;
                    let ran = {
                        let mut each = |line: &[u8]| {
                            let changed = kept.line_with_usage(line, |said| {
                                // default: without an account and a readable clock there is no timed observation.
                                if let (Some(account), Ok(at)) = (round.account.as_ref(), self.clock.now()) {
                                    teller.usage_observed(account, at, said.clone());
                                }
                            });
                            // The usage of the account changes as calls are made under it, which a program whose stream
                            // says none of it says by a start of its own, once the loop finds it due: asked for as each
                            // call comes, the loop reading it at most once in the spacing.
                            if let Some(account) = asks.due(
                                &kept.stream,
                                using.program.as_ref(),
                                account::named(round.account.as_ref()),
                            ) {
                                teller.usage_due(account);
                            }
                            // The service serves the round: a wait every work shares need not wait for its end.
                            if !told_answered && kept.stream.answered() {
                                told_answered = true;
                                teller.answered();
                            }
                            // What the calls have come to so far, against the lines of its history, is
                            // told as it changes: a call's tokens come as it begins and again as it ends, so its cost
                            // grows after the count does. No record holds it, and the owner reads it while the round
                            // runs. A partial message that no call or return depends on changes none of it, and is
                            // most of a stream's lines: pricing every call again for each would grow with the square
                            // of the calls.
                            if changed {
                                let calls = kept.calls();
                                // What the calls cost so far is not known where some are of a model no earlier
                                // report prices.
                                let usd = (!kept.stream.unpriced()).then(|| kept.stream.cost().0);
                                let mut going = Going::of(&round.lines, calls.count, calls.last, usd);
                                let error = kept.stream.error();
                                if error.is_none() {
                                    erring = None;
                                }
                                // default: where the clock cannot be read, no error is told until it can.
                                if let (Some(message), Ok(now)) = (error, self.clock.now()) {
                                    going.reported = Some(Reported {
                                        message: message.to_string(),
                                        since: *erring.get_or_insert(now.0),
                                    });
                                }
                                if going != told_going {
                                    told_going = going.clone();
                                    teller.going(round.number, going);
                                }
                            }
                            // A program its stream says will not end by itself is stopped, its round failed for the
                            // cause the stream says.
                            if kept.stream.stopped().is_some()
                                && let Some(enough) = enough.take()
                            {
                                // default: the send fails only where the try already ended, and then no one waits
                                // for the `enough`.
                                let _ = enough.send(());
                            }
                        };
                        // A program that cannot be started printed no result and never began: it is the command line
                        // failing to run, which holds every work, whatever its words say of why.
                        let stdin = Some(start.stdin);
                        process::streamed(command, stdin, Some(&group), stop, Some(got_enough), &mut each).await
                    };
                    // What the hook wrote for the calls after the program's last line is the try's too, and so is the
                    // account's usage they took.
                    kept.calls_in();
                    if let Some(account) = asks.due(
                        &kept.stream,
                        using.program.as_ref(),
                        account::named(round.account.as_ref()),
                    ) {
                        teller.usage_due(account);
                    }
                    // Each compaction of the try is recorded while the round is still under
                    // way, however the try ended; and so is what the calls of a try whose program ran came to. What a
                    // try took whose program ended with no result to say it, as one that crashed or was stopped, is its
                    // calls at their models' prices.
                    let compactions = marked(&compacted).await?;
                    let priced = ran.is_ok() && kept.stream.estimated();
                    let measures = kept.measures(given, before, priced);
                    tell_try(teller, line, n, compactions, measures);
                    // The session the program said it runs in, by its own id, which a program that names its sessions
                    // is gone on in under at the line's next round.
                    if let Some(id) = kept.stream.session() {
                        teller.said_session(n, id.to_string());
                    }
                    // What the program left running in its group, stopped as it ended, is counted with the try, before
                    // its round ends.
                    // default: an `Err` of the run is taken in the `match` just below, so only an ended run's left
                    // processes are counted here.
                    if let Ok(Ran::Ended { left, .. }) = &ran
                        && *left > 0
                    {
                        teller.left_behind(round.number, n, *left);
                    }
                    let ran = match ran {
                        Ok(ran) => ran,
                        Err(process::RunFailed { why, .. }) => {
                            let said = program::Fields::default();
                            let kind = failure::of(&why, &said, None, using.program.as_ref());
                            return Ok(Carried::Failed(why, kind, said, kept.stream.spent()));
                        }
                    };
                    let Ran::Ended { status, stderr, .. } = ran else {
                        // Stopped as its stream said it would not end by itself, the round failed for the cause it
                        // said, having taken what its calls cost.
                        if let Some(stopped) = kept.stream.stopped() {
                            return Ok(stopped_by_its_stream(
                                stopped,
                                &of.beside.cost.program,
                                &kept.stream,
                                compactions,
                            ));
                        }
                        return Ok(Carried::Stopped(Spent {
                            compactions,
                            ..kept.stream.what_it_took()
                        }));
                    };
                    let stream = kept.done()?;
                    let stderr = String::from_utf8_lossy(&stderr).into_owned();
                    // A session begun before its first round was cut off, or one the program no longer has, is tried
                    // the other way, once.
                    if !status.success() && !tried && stream.refused(begin, &stderr) {
                        if begin == Begin::Resume && !recorded {
                            teller.session_began(line.to_string(), Why::Lost);
                        }
                        begin = begin.other();
                        tried = true;
                        continue;
                    }
                    break (Some(status), stream, stderr, compactions);
                }
            }
        };
        // What the round committed is handed in with its return, where its line may change the work and the return asks
        // for no call: the run decides that as it takes the return ([`decide::run::next`]), the head being read here
        // whatever the return asks for, since the check of a line that changes only tests reads it. A change found
        // at the end of a round that only reads is none of its own, and the outside's. A round that fails hands in
        // nothing: what it committed is read at the end of the round that takes it up. What a round of a line that
        // changes only the project's tests began on is what the engine kept of it before its program was started
        // ([`kept_start`]), never the latest version of the head the records keep. While another cell that may change
        // the work waits for the results of its calls, the branch is read by none of the round's ends: what it holds is
        // that cell's, handed in by the run entered for its results.
        // What the round changed outside the tests is taken back before the branch is read, so that what is read and
        // looked at is the branch as it stands after.
        if let Some(testing) = testing.as_mut()
            && !self.was_cancelled(round.work)
        {
            let began = testing.began.as_deref();
            testing.restored = Some(self.restore_after(round, began, teller).await);
        }
        let committed = read_at_the_end(&of.project(), &place, &mut looking, round.cell.reads_only, teller).await;
        let had_result = stream.has_result();
        let read = stream.read(&of.beside.cost.program).map(|mut read| {
            read.spent.compactions = compactions;
            read
        });
        let read = read.map_err(|mut no| {
            if let Some(spent) = &mut no.spent {
                spent.compactions = compactions;
            }
            no
        });
        // A failure whose result was read took what the result says; one with none, what is not known. Its kind is
        // told by what the program's stream said of the service's errors, what it reported and what it took. A return
        // the stream holds is read however the program exited: the one the command line took, or the last attempt of
        // one it gave up on, after which it exits with an error.
        let failed = |why: String, report: &str, said: program::Fields, spent: Option<Spent>| {
            Ok(failed_round(
                why,
                report,
                said,
                spent,
                &*self.clock,
                using.program.as_ref(),
            ))
        };
        let command = &using.command;
        let read = match (read, status) {
            (Ok(read), _) => read,
            (Err(no), Some(status)) if status.success() => {
                return failed(no.why, &no.report, no.said, no.spent);
            }
            (Err(no), Some(status)) => {
                let (why, report) = match had_result {
                    true => (no.why, no.report),
                    false => {
                        let tail = process::tail(stderr.trim().as_bytes());
                        (tail.clone(), tail)
                    }
                };
                let ended = process::ended(&of.beside.cost.program, command, status, &why);
                return failed(ended, &report, no.said, no.spent);
            }
            // A try the engine that ended left, which printed no return to take: what its result said, where it printed
            // one, or that its engine ended before it saw it end, in the words beside the flows, which fails as a crash
            // does.
            (Err(no), None) => {
                let (why, report) = match had_result {
                    true => (no.why, no.report),
                    false => {
                        let cut_off = &of.beside.cost.program.cut_off;
                        (
                            flow::agents::fill(cut_off, &[("command", command.as_str())]),
                            String::new(),
                        )
                    }
                };
                return failed(why, &report, no.said, no.spent);
            }
        };
        match returns::came(&read.structured, flow, &round.cell, &of.beside) {
            Ok(reading) => {
                let mut came = reading.came;
                // A branch that cannot be read fails the round: what it holds is not nothing, and a return taken with
                // nothing handed in would lose what the round committed.
                let committed = match committed {
                    Ok(committed) => committed,
                    Err(why) => return Ok(branch_unreadable(&why, read.spent)),
                };
                // A look that could not be made says nothing of what the round changed, which fails it rather than
                // take its change as tests.
                if let Some(Err(unmade)) = testing.as_ref().and_then(|testing| testing.restored.as_ref())
                    && unmade.files.is_empty()
                {
                    return Ok(Carried::Failed(
                        unmade.said(&flow.waits.paused),
                        Failure::Other,
                        program::Fields::default(),
                        read.spent,
                    ));
                }
                came.read = committed;
                // What a return that asks for calls is judged by for having moved the work on: the branch of a line that
                // may change it, since what moves under a line that only reads is none of its doing.
                if !came.asks.is_empty() && !round.cell.reads_only {
                    came.branch_tree = looking.branch_tree().map(str::to_string);
                }
                // What the returns of the run sent back before this one, which it completes, said and was not told was
                // wrong (`decide::run::carried`). A return that asks for calls completes nothing: what stood before it
                // is kept by the deciding code, without what the faults name (`decide::run::together`).
                let mut carried = engine::carried(flow, work, round.run)?;
                if !came.asks.is_empty() {
                    carried = decide::run::Together::default();
                }
                // While another cell that may change the work waits for results, nothing of the branch is taken, but a
                // return that deals with what an act of the engine's after the cell wrote, itself or in the returns it
                // completes, is told whether the branch holds what the act reads (decision
                // a-version-read-at-a-rounds-end-is-that-rounds).
                if let Err(why) = see_what_a_held_read_leaves(
                    &place,
                    &looking,
                    round.cell.reads_only,
                    &mut came,
                    &carried.dealt_with,
                    |named| engine::answered_by(flow, work, round.run, named),
                )
                .await
                {
                    return Ok(branch_unreadable(&why, read.spent));
                }
                let restored = testing.as_ref().and_then(|testing| testing.restored.as_ref());
                let outside = match round.cell.tests_only {
                    true => outside_tests(work, (round.run, round.number), restored),
                    false => Vec::new(),
                };
                if let Err(why) = looks_at_the_end(
                    of,
                    &place,
                    (flow, &round.cell, round.kept.as_ref()),
                    &mut came,
                    (&reading.protected, &reading.expected),
                    outside,
                )
                .await
                {
                    return Ok(Carried::Failed(
                        why,
                        Failure::Other,
                        program::Fields::default(),
                        read.spent,
                    ));
                }
                if let Err(why) = looking.lists_handed_in(&place, round.cell.reads_only, &mut came).await {
                    return Ok(branch_unreadable(&why, read.spent));
                }
                Ok(Carried::Came(Box::new(came), read.spent))
            }
            Err(why) => Ok(Carried::Failed(
                why,
                Failure::Unreadable,
                program::Fields::default(),
                read.spent,
            )),
        }
    }

    fn ended_by_hand(&self) -> std::sync::MutexGuard<'_, BTreeSet<(WorkNumber, RunId, usize)>> {
        // default: a poisoned lock of the set is recovered, as an entry is whole or absent.
        (self.ended_by_hand.lock()).unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Answers for a round that was stopped. One ended by hand is cut off as any other round may be, and its work goes
    /// on, so it is judged as such a round is: its work waits for the owner where it is over its budget, what it cost
    /// is not known, or `owed` says a restore is. A round stopped with its work's run has no next round to hold back.
    fn end_stopped(&self, round: &Round, reply: RoundReply, spent: Spent, owed: Option<String>) {
        let by_hand = self.ended_by_hand().remove(&(round.work, round.run, round.number));
        let why = by_hand.then(|| {
            (self.to_wait(round, &spent).into_iter())
                .chain(owed)
                .reduce(|first, then| format!("{first}{}{then}", round.flow.waits.paused.between))
        });
        match why.flatten() {
            Some(why) => reply.ended_and_paused(Came::stopped(), spent, why),
            None => reply.ended(Came::stopped(), spent),
        }
    }

    /// The works whose rounds were stopped because the work was cancelled.
    fn cancelled_works(&self) -> std::sync::MutexGuard<'_, BTreeSet<WorkNumber>> {
        // default: a poisoned lock of the set is recovered, as an entry is whole or absent.
        (self.cancelled.lock()).unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn was_cancelled(&self, work: WorkNumber) -> bool {
        self.cancelled_works().contains(&work)
    }

    /// Takes back what the round, which began on `began`, changed outside the project's tests.
    async fn restore_after(
        &self,
        round: &Round,
        began: Option<&str>,
        teller: &Teller,
    ) -> Result<Option<restoring::Made>, restoring::Unmade> {
        let of = match self.of(&round.item) {
            Ok(of) => of.frozen(),
            Err(why) => {
                return Err(restoring::Unmade {
                    files: Vec::new(),
                    agents: None,
                    why,
                });
            }
        };
        let place = git::place(&self.data, &git::tag(&self.installation), round.work);
        let (project, main, declared) = (of.project(), of.main(), of.declared());
        let restoring = restoring::Restoring {
            project: &project,
            place: &place,
            main: &main,
            tests: tests_only::paths(&declared.declaration),
            whose: Whose {
                item: round.item.number,
                work: round.work,
            },
            teller,
        };
        restoring.after(round.run, round.number, began).await
    }

    /// The restore of a round that is stopped with nothing carrying it out, whose work was not cancelled: from the head
    /// it began on, where the records hold it. One that cannot be made is kept as owed.
    async fn restore_stopped(&self, round: &Round, teller: &Teller) {
        let began = (round.kept.began_on.iter()).find(|b| b.run == round.run && b.round == round.number);
        let Some(began) = began else {
            return;
        };
        if self.was_cancelled(round.work) {
            return;
        }
        // default: a project that cannot be read has no branch to take back, and no round of the work can run on it.
        let Ok(of) = self.of(&round.item) else {
            return;
        };
        let _turn = of.turns.of(round.work).lock_owned().await;
        if let Err(unmade) = self.restore_after(round, began.head.as_deref(), teller).await {
            of.turns.owes(round.work, Some(unmade.files));
        }
    }

    /// The program's command line for a start of it, `start`, as the program in use makes it, in the worktree `dir`,
    /// given the environment every start of every program is given ([`cli::environment`]): the program's own
    /// variables, its directory, the credential of the account it runs under (the engine's directory and its token, or
    /// its login directory), the variables its project's declaration names and those
    /// every agent's program has beside the flows; `temp` as `TMPDIR` in place of the engine's, the work's own
    /// temporary directory or, of an isolated trial, a private one; and `lines` added to it, which give its git the
    /// hook that ends each commit with the item and the work ([`commit_lines::environment`]).
    #[expect(clippy::too_many_arguments, reason = "each is a part of the command line's start")]
    fn started(
        &self,
        purpose: Purpose<'_>,
        using: &Using,
        start: &program::Start,
        dir: &Path,
        of: &Of,
        credential: &Credential,
        temp: &Path,
        lines: &[(String, String)],
    ) -> Command {
        let mut command = crate::programs::command(purpose);
        let env = cli::environment(
            &self.settings_now().agents,
            using.program.as_ref(),
            &self.data,
            self.engine.iter().cloned(),
            &of.declared().declaration.environment,
            &of.beside.refused.environment,
            credential,
        );
        command
            .args(using.program.address_arguments(&env))
            .args(&start.args)
            .env_clear()
            .envs(env)
            .env("TMPDIR", temp)
            .current_dir(dir);
        command.envs(lines.iter().cloned());
        command
    }

    /// Rounds and pings defer compaction only where the line and the level both opt into a fresh session.
    fn compact_at(&self, program: &dyn Program, anew_at_limit: bool, level: &str) -> Result<Option<u64>, String> {
        let settings = self.settings_now();
        if anew_at_limit
            && settings
                .agents
                .levels
                .get(level)
                .is_some_and(|entry| entry.new_session_at.is_some())
        {
            return Ok(program.deferred_compaction());
        }
        settings.compact_at(program.name(), level)
    }

    /// The id the program in use knows the session of this number of the line by: where the engine names sessions, the
    /// one it works out for it, `session`; where the program does, the one its tries said, as the work's records keep
    /// it, `on_line` saying whether a round is of the line; none of a session it has said none of.
    fn session_id(
        &self,
        using: &Using,
        work: &Work,
        line: &str,
        on_line: impl Fn(RunId, usize) -> bool,
        number: u32,
        session: Uuid,
    ) -> Option<String> {
        match using.program.naming() {
            program::Naming::Engine => Some(session.to_string()),
            program::Naming::Program => work::sessions::said_id(work, line, on_line, number).map(str::to_string),
        }
    }

    /// What came of taking main in as the round's run started, as it was kept; taken in and kept first at the run's
    /// first round. None for a later round of a run that kept nothing, which started before its cell took main in, and
    /// for a run entered for the results of calls, which goes on with what the run that asked for them began.
    /// With it, whether the repository's configuration was found to name nothing just now, by a take-in made here that
    /// went through, and not read back from what an earlier process kept or refused.
    pub(crate) async fn caught_up(
        &self,
        round: &Round,
        place: &git::Place,
        of: &Of,
    ) -> Result<Option<(CaughtUp, bool)>, String> {
        let at = catch_up::kept_at(&self.data, round.work, round.run);
        let named = || at.display().to_string();
        match tokio::fs::read(&at).await {
            Ok(kept) => {
                let caught = serde_json::from_slice(&kept).map_err(|e| format!("{}: {e}", named()))?;
                return Ok(Some((caught, false)));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", named())),
        }
        // A return that asks for calls ends its run, so their results are the first round of a run of their own. Main
        // taken in there would move the head past the commit those calls ran on.
        if round.number != 1 || matches!(round.given, work::Given::Results(_)) {
            return Ok(None);
        }
        let whose = Whose {
            item: round.item.number,
            work: round.work,
        };
        // A run entered for the results of calls takes nothing in, but it goes on from an earlier run of its cell.
        let earlier = |s: &decide::Started| s.cell == round.cell.id && s.run.0 < round.run.0;
        let last = round.kept.records.started.iter().rev().find(|s| earlier(s));
        let first = last.is_none();
        let batches = driver::mq::batches(&round.flow, &round.kept);
        if batches {
            // The writing starts from main once. The batch brings the finished work and a newer main together.
            if !first || round.flow.engine_asks_in.as_ref() != Some(&round.cell.id) {
                return Ok(None);
            }
        }
        let caught = catch_up::take_in(&of.project(), place, &of.main(), (round.run, first), whose).await;
        // The round is told only that main was not taken in; why is for whoever runs the engine.
        let refused_now = match &caught.outcome {
            catch_up::Outcome::Failed { why } => {
                engine_log::say!("main could not be taken into the branch of {}: {why}", round.work);
                false
            }
            _ => true,
        };
        let kept = serde_json::to_vec_pretty(&caught).map_err(|e| format!("{}: {e}", named()))?;
        // Written whole or not at all, so that a stop in the middle leaves no file the run's rounds cannot read.
        let writing = at.with_extension("json.part");
        write(&writing, &kept).await?;
        tokio::fs::rename(&writing, &at)
            .await
            .map_err(|e| format!("{}: {e}", named()))?;
        Ok(Some((caught, refused_now)))
    }

    /// Of a round given again, or stopped, after the process of the engine that gave it ended while a try of it ran:
    /// that try, as what it kept of its stream says, where its program said it began, reached the service or printed
    /// its result; none where the round kept no such try. What came of it is said to the loop, where `teller` is given,
    /// as any try's is, but for what the records hold of it already, told by the process that ended: each compaction of
    /// it as the session reopened, what its calls came to, where the stream kept the start of each, and that the
    /// service answered it. It is read whatever the settings now say of the round's item, its project or its level, and
    /// whether or not its worktree is there: what came before the session's messages that they no longer say is left
    /// out of its measures. A try that no program of those registered reads, as one that ran with a program this build
    /// does not register, is not read: why.
    async fn left(&self, round: &Round, teller: Option<&Teller>) -> Result<Option<Left>, String> {
        let (flow, work) = (&*round.flow, &*round.kept);
        let base = self.kept(round);
        let left = left_try(&base, self.programs.registered()).await;
        let Some((n, mut stream)) = left.map_err(|no| no.said(&self.program, |at| at.display().to_string()))? else {
            return Ok(None);
        };
        stream.learned = self.learned(flow, work, stream.program().as_ref());
        let line = (round.cell.line.as_deref()).ok_or_else(|| format!("the cell {} names no line", round.cell.id))?;
        // What the try ran on, as the records say it began on it or else as the try kept it, and the account it ran
        // under; and what its message filled, which the records lack where the process of the engine that began it
        // ended before it recorded it.
        let ran = (work.ran.iter()).rfind(|r| r.run == round.run && r.round == round.number && r.attempt == n);
        let entered = entered_of(&kept::entered_at(&base, n), self.programs.registered().earlier().name()).await?;
        let ran_on = ran.map(|ran| &ran.on).or(entered.as_ref().map(|e| &e.on));
        let account = match ran_on {
            Some(on) => on.account.clone(),
            None => account::named(round.account.as_ref()).map(str::to_string),
        };
        let profile = account::profile(&self.data);
        let on = ran_on.cloned().or_else(|| {
            // default: a round under no account runs with no program and has no `on`.
            let program = program_of(round.account.as_ref())?;
            (self.settings_now())
                .ran_on(
                    program,
                    round.item.level.as_deref(),
                    &round.cell,
                    &profile,
                    account.as_deref(),
                )
                // default: a try that the settings can no longer place has no `on`, and no earlier messages are then
                // counted for it.
                .ok()
        });
        // What came before the session's messages, as the session kept it when it began.
        let InSession { number, .. } = cli::in_session(flow, work, line, round.run, round.number);
        let session = session::session(self.installation, round.work, line, number);
        // A file the session did not keep is none; one it kept and that cannot be read is why, and no part of the try's
        // measures is left out for it.
        let begun = |what| {
            let at = system::kept_at(&self.data, session, what);
            match std::fs::read_to_string(&at) {
                Ok(text) => Ok(Some(text)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(format!("{}: {e}", at.display())),
            }
        };
        let (system, form) = (begun(system::Begun::System)?, begun(system::Begun::Form)?);
        let mut before = match &on {
            Some(on) => before_messages(
                on,
                account.as_deref(),
                // default: a part the session did not keep is none, as the comment above says, and counts as no earlier
                // text.
                system.as_deref().unwrap_or_default(),
                // default: a part the session did not keep is none, as the comment above says, and counts as no earlier
                // text.
                form.as_deref().unwrap_or_default(),
            ),
            None => BTreeMap::new(),
        };
        for (part, there) in [("system", system.is_some()), ("schema", form.is_some())] {
            if !there {
                before.remove(part);
            }
        }
        // What the try was given.
        let told = tokio::fs::read_to_string(kept::at(&base, n).0)
            .await
            .map_err(|e| format!("{}: {e}", kept::at(&base, n).0.display()))?;
        let given = told.chars().count() as u64;
        // What the records hold of it already: the compactions told since it began, and its measures.
        let since = ran
            .map(|r| r.at)
            .or_else(|| work::sessions::began_at(work, round.run, round.number));
        let compacted = (work::sessions::of_line(work, line))
            .filter(|s| s.why == Why::Compacted && since.is_some_and(|at| at < s.at))
            .count();
        let compactions = marked(&base.with_extension("compacted")).await?;
        // default: the count of compactions clamps at the largest u32, which only a count beyond four billion reaches.
        let more = compactions.saturating_sub(u32::try_from(compacted).unwrap_or(u32::MAX));
        let measured = (work.measured.iter()).any(|m| m.run == round.run && m.round == round.number && m.attempt == n);
        // A stream kept before the start of each call was kept with it tells the calls' cost and not their prompts:
        // its measures are not known, and none are said, which no record would tell from a try that made no call.
        let starts = stream.own.count > 0 || stream.took().is_none();
        if !starts {
            engine_log::say!(
                "{}: the try {n} of the round {} of run {} kept no start of its calls: what they came to is not \
                 recorded",
                round.work,
                round.number,
                round.run.0
            );
        }
        let priced = stream.estimated();
        let measures = (!measured && starts)
            .then(|| measures(&stream, given, before, priced))
            .flatten();
        let filled = (work.filled.iter()).any(|f| f.run == round.run && f.round == round.number && f.attempt == n);
        // The service served the round: a wait every work shares need not wait for its end.
        if let Some(teller) = teller {
            if let Some(entered) = entered {
                if ran.is_none() {
                    teller.ran_on(n, entered.on);
                }
                if !filled {
                    teller.filled(n, entered.fills);
                }
            }
            tell_try(teller, line, n, more, measures);
            let said =
                (work.said_sessions.iter()).any(|s| s.run == round.run && s.round == round.number && s.attempt == n);
            if !said && let Some(id) = stream.session() {
                teller.said_session(n, id.to_string());
            }
            if stream.answered() {
                teller.answered();
            }
        }
        // default: older carriers left a copy of the message here. There is nothing to clean up for a newer try.
        let _ = tokio::fs::remove_file(base.with_extension("again.md")).await;
        Ok(Some(Left { stream, compactions }))
    }

    /// What a round stopped with nothing carrying it out took: what its last try took, as what it kept of its stream
    /// says ([`Inner::left`]); nothing where it kept none. Where `teller` is given, as for a round this process never
    /// gave, what came of the try is told as well; a round this process gave had it told by its carrying, which has
    /// ended. What cannot be read is not known.
    async fn left_spent(&self, round: &Round, teller: Option<&Teller>) -> Spent {
        match self.left(round, teller).await {
            Ok(Some(left)) => spent_of(left),
            Ok(None) => Spent::NOTHING,
            Err(why) => {
                engine_log::say!("{}: what the stopped round's try took was not read: {why}", round.work);
                Spent::not_known()
            }
        }
    }

    /// What a fork took that began and was not recorded as ended: what the streams of its starts say, each kept as it came
    /// beside the round's, the hook's lines for calls it did not take among them, as a round's stream is read where the
    /// engine ended on it ([`left_try`]), and priced by the work's historical session reports.
    /// A fork has the files of each of its starts, one after another from the number it began at, so that one that ran
    /// again under another account counts both. Nothing where no start of it had begun its files, its program not having
    /// been started; not known where what it kept cannot be read, no record of its round names the program it ran with, or
    /// that program is not one the engine can run.
    async fn fork_spent(&self, left: &ForkLeft) -> Took {
        let base = kept::base(&self.data, left.work, left.run, left.round);
        // default: a base path always has a file name, which only shapes the names of the files beside it.
        let name = base.file_name().unwrap_or_default().to_string_lossy().to_string();
        let Some(ran_with) = left.program.as_deref() else {
            engine_log::say!(
                "{}: what the fork took was not read: no start of it names its program",
                left.work
            );
            return Took::not_known();
        };
        let program = match self.using(ran_with) {
            Ok(using) => using.program,
            Err(why) => {
                engine_log::say!("{}: what the fork took was not read: {why}", left.work);
                return Took::not_known();
            }
        };
        let mut took = None;
        for n in left.n.. {
            if left.next_file.is_some_and(|end| n >= end) {
                break;
            }
            let at = |what: &str| base.with_file_name(format!("{name}.fork.{n}.{what}"));
            if !at("message.md").exists() {
                break;
            }
            let printed = match tokio::fs::read(at("stream.jsonl")).await {
                Ok(printed) => printed,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => {
                    engine_log::say!("{}: what the fork {n} took was not read: {e}", left.work);
                    return Took::not_known();
                }
            };
            let mut stream = cli::Stream::of(&program);
            let lines = || printed.split(|b| *b == b'\n');
            for line in lines() {
                stream.line(line);
            }
            // The calls a hook appended that the stream did not take in before the engine ended.
            let calls_at = at("calls");
            let calls = match Tail::of(&calls_at).lines() {
                Ok(calls) => calls,
                Err(e) => {
                    engine_log::say!(
                        "{}: what the fork {n} took was not read: {}: {e}",
                        left.work,
                        calls_at.display()
                    );
                    return Took::not_known();
                }
            };
            let kept_lines: std::collections::BTreeSet<&[u8]> = lines().collect();
            for call in calls {
                if !kept_lines.contains(call.as_slice()) {
                    stream.line(&call);
                }
            }
            stream.learned = self.fork_prices(program.as_ref(), &left.prices, &stream);
            if let Some(spent) = stream.fork_took() {
                // default: with no fork counted before, this fork's spend is the whole so far.
                took = Some(took.map_or(spent, |earlier| plus(earlier, spent)));
            }
        }
        // default: a fork's spend is none only where every line of its stream was read and it holds no result and no
        // call ([`cli::Stream::fork_took`]), so no stream that took anything is a spend of nothing; a stream that could
        // not be read returned not known above.
        took.unwrap_or(Took::NOTHING)
    }

    /// What the last start of the fork ran on, as the file kept beside its stream says, over the starts [`Inner::fork_spent`]
    /// counts; none where it says none.
    async fn fork_ran_as(&self, left: &ForkLeft) -> Option<RanAs> {
        let base = kept::base(&self.data, left.work, left.run, left.round);
        let mut on = None;
        for n in left.n.. {
            if left.next_file.is_some_and(|end| n >= end)
                || !base.with_extension(format!("fork.{n}.message.md")).exists()
            {
                break;
            }
            on = kept_ran_as(&base, n).await;
        }
        on
    }

    /// Where what the round was told and returned are kept, without the extension.
    fn kept(&self, round: &Round) -> PathBuf {
        kept::base(&self.data, round.work, round.run, round.number)
    }

    /// Puts what the owner said where the round's hook gives it to the round's session after its program's next use
    /// of a tool, in the words of `said` in the message's file; and keeps which versions wait there, and which the
    /// hook gave. Once the round's program has ended, nothing is put: the words stay new to the cell, which runs again
    /// for them. What cannot be put is said on the standard error, and the words stay new to the cell all the same.
    async fn tell(&self, round: &Round, told: Telling) {
        let failed =
            |why: String| engine_log::say!("{}: what the owner said was not handed to its round: {why}", round.work);
        let Some(program) = program_of(round.account.as_ref()) else {
            return failed("the round runs under no account".to_string());
        };
        let using = match self.using(program) {
            Ok(using) => using,
            Err(why) => return failed(why),
        };
        let said = match self.of(&round.item) {
            Ok(of) => {
                // default: a telling that puts no version into the round names no writer, as there is none to name.
                let by = told.versions.first().map_or_else(String::new, |(block, at)| {
                    context::written_by(&round.flow, &of.beside, &round.kept, block, *at)
                });
                said(&of.beside, &told, &by)
            }
            Err(why) => return failed(why),
        };
        let key = (round.work, round.run, round.number);
        let Some(state) = (self.said.lock().expect("the tellings' lock")).get(&key).cloned() else {
            return;
        };
        let state = state.lock().await;
        if state.ended {
            return;
        }
        if let Err(why) = words(&self.kept(round))
            .put(&said, &told.versions, using.program.as_ref())
            .await
        {
            failed(why);
        }
    }

    /// As the round's program has ended, takes back what waits for its hook, and says what the hook gave the round, as
    /// its files of words keep it: those versions are put into it. What waited and was never given stays new to the
    /// cell. The files are read the same whichever process of the engine put the words, so that words the hook gave a
    /// try that a process that ended left are the round's too, and are not given again.
    async fn heard(&self, round: &Round, teller: &Teller) {
        let key = (round.work, round.run, round.number);
        let Some(state) = (self.said.lock().expect("the tellings' lock")).remove(&key) else {
            return;
        };
        let mut state = state.lock().await;
        state.ended = true;
        self.hook_gave(round, teller).await;
    }

    /// Takes back what waits for the round's hook, whose program has ended, and says what the hook gave the round, as
    /// its files of words keep it: those versions are put into it, and what waited and was never given stays new to the
    /// cell. It reads only the files, so that a round this process gave and one a process that ended left, given again
    /// or stopped, are read alike.
    async fn hook_gave(&self, round: &Round, teller: &Teller) {
        let words = words(&self.kept(round));
        let unreadable = |why: String| {
            engine_log::say!(
                "{}: what the round's hook was given could not be read: {why}",
                round.work
            );
        };
        if let Err(why) = words.take_back().await {
            unreadable(why);
        }
        let (given, unknown) = match words.given().await {
            Ok(given) => given,
            Err(why) => return unreadable(why),
        };
        for at in unknown {
            engine_log::say!(
                "{}: {} keeps no versions of the owner's words it gave, which stay new to the cell",
                round.work,
                at.display()
            );
        }
        if !given.is_empty() {
            teller.said_to_round(given);
        }
    }

    /// The reason a work waits for the owner where a round failed and took it past what it may spend, which is `over`:
    /// the failure with its cause after a colon and `over` after it, in the words beside the flows and the project's, as
    /// two reasons to wait are joined; and, where the project's words are not there, in why they are not.
    fn failed_and_over(&self, round: &Round, why: &str, over: &str) -> String {
        let between = &round.flow.waits.paused.between;
        let cause = flow::agents::sentence(why);
        match self.of(&round.item) {
            Ok(of) => {
                let failed = flow::agents::fill(&of.beside.cost.work.failed, &[("why", &cause)]);
                format!("{failed}{between}{over}")
            }
            Err(not) => format!("{cause}{between}{over} ({not})"),
        }
    }

    /// Why the work is to wait for the owner as the round ends, where it does: the round took it over its budget, or
    /// what some of its spend cost is not known; each that holds. A work whose flow never ends waits for neither (decision
    /// a-work-that-never-ends-is-held-to-no-budget): each counts over a life that has no end, and the work's project's
    /// root card shows what it spent over the last 24 hours instead.
    fn to_wait(&self, round: &Round, spent: &Spent) -> Option<String> {
        if round.flow.flow.never_ends() {
            return None;
        }
        let reasons: Vec<String> = [self.over_budget(round, spent), self.unpriced(round, spent)]
            .into_iter()
            .flatten()
            .collect();
        // Two reasons are joined in the words beside the flows.
        (!reasons.is_empty()).then(|| reasons.join(&round.flow.waits.paused.between))
    }

    /// Why the work is to wait for the owner, where what some of what it spent since it started, or was last let on
    /// after the engine paused it, cost is not known: of the round, or of a keep-warm ping or fork that ended since,
    /// calls the program reported no cost of, of a model no earlier report of the work prices. What the work has spent
    /// then cannot be held to its budget, so it goes on only where the owner lets it; in the project's
    /// words, or, where the project has none, in why it has none.
    fn unpriced(&self, round: &Round, spent: &Spent) -> Option<String> {
        let work = &round.kept;
        let since = stretch(work);
        let beside = (work.spent_beside_rounds().iter()).any(|call| call.at > since && call.spent.took.unpriced);
        if !spent.took.unpriced && !beside {
            return None;
        }
        // Where the project's words are not there, the work waits all the same, saying why they are not.
        Some(match self.of(&round.item) {
            Ok(of) => of.beside.cost.work.unpriced.clone(),
            Err(not) => not,
        })
    }

    /// Why the work is to wait for the owner, where the round took it over what it may spend: everything its rounds
    /// have spent, this one with them, is more than the bar its budget sets it, which each letting-on after a pause
    /// for the budget raises (`driver::budget`); in the project's words, or, where the project has none, in why it has
    /// none. The words say the bar, which is what the work may spend
    /// and what the owner reads beside what it has spent, and what letting the work on allows it beyond the bar, which
    /// is what the owner's button buys.
    fn over_budget(&self, round: &Round, spent: &Spent) -> Option<String> {
        let budget = self.settings_now().budget()?;
        let bar = budget.bar(&round.kept);
        // No other round of the work ended while this one was under way: a work has one round under way at a time. The
        // pings of its other lines that ended meanwhile are not in what the round was given, and count at the next
        // round's judgment: at most as many as a wait of each other session is worth.
        let beside = (round.kept.spent_beside_rounds().iter())
            .map(|call| call.spent.took.usd_micros)
            .sum::<u64>();
        let total = round.kept.spent.values().map(|s| s.took.usd_micros).sum::<u64>() + spent.took.usd_micros + beside;
        let dollars = |micros: u64| format!("{:.2}", micros as f64 / 1_000_000.0);
        let of = self.of(&round.item);
        (total > bar).then(|| {
            let (value, bar, more) = (dollars(total), dollars(bar), dollars(budget.let_on));
            let places = [
                ("value", value.as_str()),
                ("budget", bar.as_str()),
                ("more", more.as_str()),
            ];
            match of {
                Ok(of) => flow::agents::fill(&of.beside.cost.work.budget, &places),
                // Where the project's words are not there, the work waits all the same, saying why they are not.
                Err(not) => not,
            }
        })
    }
}

/// What comes before a session's messages in the prompt of a call on this, under this account, with this system
/// prompt and form of return, which the cache reads only where it is what the call before had: the model, the
/// account, whose cache is its own, by its name, left out where there is none, and a digest each of the system
/// prompt and the schema ([`work::Measures::before`]). What the program says it gave the model, its version, tools
/// and agents, is added from its stream ([`measures`]); the effort is no part of it, a change of it alone having
/// missed no cache (research/cache-miss-causes.md).
fn before_messages(on: &RanOn, account: Option<&str>, system: &str, form: &str) -> BTreeMap<String, String> {
    let mut before = BTreeMap::from([
        ("model".to_string(), on.model.clone()),
        ("system".to_string(), work::digest(system)),
        ("schema".to_string(), work::digest(form)),
    ]);
    if let Some(account) = account {
        before.insert("account".to_string(), account.to_string());
    }
    before
}

impl Inner {
    /// The lock of the line of the work, made where it has none.
    fn lock(&self, work: WorkNumber, line: &str) -> Arc<tokio::sync::Mutex<()>> {
        // default: recovers the map of line locks from a poisoned lock, whose data is still sound.
        let mut locks = self.in_work.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        locks.entry((work, line.to_string())).or_default().clone()
    }

    /// The lock of the place of the work's worktree, which the forks of an ended work hold beside their line's, whatever
    /// their lines, from their look there until what stands in is taken away: they share that one place. Kept among the
    /// forks' locks under the empty name, which no line has.
    fn place_lock(&self, work: WorkNumber) -> Arc<tokio::sync::Mutex<()>> {
        self.fork_lock(work, "")
    }

    /// The lock the forks of the line of the work hold, made where it has none.
    fn fork_lock(&self, work: WorkNumber, line: &str) -> Arc<tokio::sync::Mutex<()>> {
        // default: recovers the map of fork locks from a poisoned lock, whose data is still sound.
        let mut locks = self.forks.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        locks.entry((work, line.to_string())).or_default().clone()
    }

    /// Sends the session of the ping its keep-warm message, with the command line of the session's last round, which
    /// the cache keeps the session under, and gives what it took; or why it failed, with what it took. A session whose
    /// line has a round under way is not pinged, and a ping that has not ended by the time the cache lets the session
    /// go is stopped, since after that it would write the session again for nothing. The program is let use no tool, so
    /// that it changes nothing in the worktree beside the rounds of the work's other lines. What the service said of
    /// the usage of the account it ran under is put in `usage`, and how many processes its program left running in
    /// its group as it ended, which were stopped, in `left_running`.
    async fn ping(
        &self,
        ping: &Ping,
        usage: &mut Vec<(Time, driver::Said)>,
        left_running: &mut usize,
        started: &mut Option<RanAs>,
    ) -> Result<Spent, (String, Spent)> {
        let failed = |why: String| (why, Spent::NOTHING);
        let of = self.of(&ping.item).map_err(failed)?;
        let said = &of.beside.cost.ping;
        let fill = flow::agents::fill;
        let (flow, work, line) = (&*ping.flow, &*ping.kept, ping.line.as_str());
        let lock = self.lock(ping.work, line);
        let Ok(_one) = lock.try_lock() else {
            return Err(failed(said.under_way.clone()));
        };
        // A work that waits is on the version installed, whose flow places its cells.
        let line_of = |cell: &CellId| (flow.cells.iter().find(|c| c.id == *cell)).and_then(|c| c.line.clone());
        let reads_only = flow.lines.get(line).is_some_and(|l| l.reads_only);
        let anew_at_limit = flow.lines.get(line).is_some_and(|l| l.anew_at_limit);
        let made = self
            .session_line(&line_of, reads_only, work, ping.work, line, ping.session, &of)
            .map_err(|no| match no {
                NoLine::Round => failed(fill(&said.no_round, &[("line", line)])),
                NoLine::System(why) => failed(fill(&said.no_system, &[("why", &why)])),
            })?;
        let SessionLine {
            id,
            run,
            number,
            on,
            system,
            form,
            permissions,
            guard,
            ..
        } = made;
        // The program its session's last call ran with, which the account it is handed out under was added for.
        let using = self.using(&on.program).map_err(failed)?;
        // The account it was handed out with, which its session's last call ran under, whose cache holds the session.
        let credential = account::credential_of(&self.tokens, ping.account.as_ref(), &of.beside.cost.check.no_account)
            .await
            .map_err(failed)?;
        let place = git::place(&self.data, &git::tag(&self.installation), ping.work);
        let dir = git::worktree(&place).map_err(failed)?;
        let base =
            kept::base(&self.data, ping.work, run, number).with_file_name(format!("ping-{line}-{}", ping.session));
        let compacted = base.with_extension("compacted");
        let words = Words {
            waiting: base.with_extension("words.json"),
            given: base.with_extension("given"),
        };
        let calls_at = base.with_extension("calls");
        cleared(&compacted).await.map_err(failed)?;
        cleared(&calls_at).await.map_err(failed)?;
        let start = using.program.ping(&RoundStart {
            model: &on.model,
            effort: on.effort.as_deref(),
            system: &system,
            form: &form,
            permissions: &permissions,
            guard: &guard,
            hooks: &cli::hooks(&compacted, &words, &calls_at, ""),
            dir: &own_files(&base, "ping"),
            compact_at: self
                .compact_at(using.program.as_ref(), anew_at_limit, &on.level)
                .map_err(failed)?,
            session: id.as_deref(),
            begin: Begin::Resume,
            message: &said.message,
        });
        write_files(&start.files).await.map_err(failed)?;
        let temp = self.made_temp(ping.work).await.map_err(failed)?;
        let command = self.started(
            Purpose::Round(&using.command),
            &using,
            &start,
            &dir,
            &of,
            &credential,
            &temp,
            &[],
        );
        let message = start.stdin;
        // The ping is given what is left of the cache's life after it was due.
        let warm_ms = using.warm_minutes.saturating_mul(60_000);
        let left = using
            .program
            .cache_ms()
            .map(|life| life.saturating_sub(warm_ms))
            // default: a program that gives no cache life leaves no time to wait, and the ping is then sent at once.
            .unwrap_or(0);
        let (enough, got_enough) = oneshot::channel();
        let timer = tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(left)).await;
            // default: the send fails only where the try already ended, and then no one waits for the `enough`.
            let _ = enough.send(());
        });
        let mut stream = cli::Stream::of(&using.program);
        stream.learned = self.learned(flow, work, using.program.as_ref());
        let mut lines = Vec::new();
        // The lines a hook appends for the calls come in the order they were made, before the program's own after
        // them ([`Keeping::calls_in`]).
        let mut calls = Tail::of(&calls_at);
        let take = |line: &[u8], stream: &mut cli::Stream, lines: &mut Vec<u8>| {
            stream.line(line);
            lines.extend_from_slice(line);
            lines.push(b'\n');
        };
        // A calls file that cannot be read fails the ping, as it fails a round's try, since the calls it holds would go
        // uncounted: why, the first time.
        let mut unreadable = None;
        let mut calls_in =
            |stream: &mut cli::Stream, lines: &mut Vec<u8>, unreadable: &mut Option<String>| match calls.lines() {
                Ok(calls) => calls.iter().for_each(|call| take(call, stream, lines)),
                Err(e) => {
                    unreadable.get_or_insert_with(|| format!("{}: {e}", calls_at.display()));
                }
            };
        let mut each = |line: &[u8]| {
            calls_in(&mut stream, &mut lines, &mut unreadable);
            stream.line_with_usage(line, |said| self.observe_usage(usage, said));
            lines.extend_from_slice(line);
            lines.push(b'\n');
        };
        let mut never = crate::held::Stop::never();
        *started = Some(ran_as(&on, account::named(ping.account.as_ref())));
        let ran = process::streamed(command, Some(message), None, &mut never, Some(got_enough), &mut each).await;
        calls_in(&mut stream, &mut lines, &mut unreadable);
        // default: the calls of this ping are taken away after it, and the next ping's `cleared` refuses a file that is
        // there and cannot be taken away.
        let _ = tokio::fs::remove_file(&calls_at).await;
        timer.abort();
        let marks = marked(&compacted).await.map_err(|why| (why, Spent::not_known()))?;
        // default: the marks of this ping are taken away after it, and the next try's `cleared` refuses a file that is
        // there and cannot be taken away.
        let _ = tokio::fs::remove_file(&compacted).await;
        // What the calls it could not read cost is not known, stopped or ended.
        let priced = || {
            let spent = stream.spent();
            Spent {
                took: Took {
                    unpriced: spent.took.unpriced || unreadable.is_some(),
                    uncounted: spent.took.uncounted || unreadable.is_some(),
                    ..spent.took
                },
                compactions: marks,
                ..spent
            }
        };
        let Ran::Ended {
            status,
            stderr,
            left: stopped,
            ..
        } = ran.map_err(|failure| failed(failure.why))?
        else {
            let minutes = (left / 60_000).to_string();
            return Err((fill(&said.stopped, &[("minutes", &minutes)]), priced()));
        };
        *left_running = stopped;
        if let Some(why) = &unreadable {
            return Err((why.clone(), priced()));
        }
        let spent = cli::took(&using.program, &lines, stream.learned.clone());
        let spent = Spent {
            compactions: marks,
            ..spent
        };
        let spent_any = spent.took.uncached_tokens + spent.took.cached_tokens + spent.took.output_tokens > 0;
        if status.success() || spent_any {
            return Ok(spent);
        }
        let end = process::tail(String::from_utf8_lossy(&stderr).trim().as_bytes());
        let why = process::ended(&of.beside.cost.program, &using.command, status, &end);
        Err((why, spent))
    }
}

/// The command line of a session's last round that ran, which the cache keeps the session under: what a keep-warm ping
/// and a fork of the session are sent with. The round, what it ran on, what the session began with as its rounds are
/// given it, and the permissions of the round's line.
struct SessionLine {
    /// The id the program in use knows the session by, where it knows one ([`Inner::session_id`]).
    id: Option<String>,
    run: RunId,
    number: usize,
    on: RanOn,
    system: String,
    form: String,
    permissions: Permissions,
    guard: Guard,
}

/// What a fork found it needs, before it reads a credential or writes anything ([`Inner::ready`]).
struct Ready<'a> {
    made: SessionLine,
    using: Using,
    now: Time,
    account: Option<&'a service::Account>,
    instead: Option<Instead>,
    /// The message the fork begins at, none where it begins at the session's end.
    begins: Option<String>,
    /// Held where the fork begins at the session's end.
    _line: Option<tokio::sync::OwnedMutexGuard<()>>,
    place: git::Place,
}

/// When a fork's prompt was last read from the cache, as the session's rounds and pings say.
fn cache_read_at(origin: &driver::history::ForkOrigin, life: Option<u64>) -> Option<u64> {
    match (origin.cache_end, origin.cache_next, life) {
        (Some(end), Some(next), Some(life)) if next.0.saturating_sub(end.0) <= life => Some(next.0),
        (end, _, _) => end.map(|time| time.0),
    }
}

/// What a ping or a fork started on the session of this round runs on, under the account of this name.
fn ran_as(on: &RanOn, account: Option<&str>) -> RanAs {
    RanAs {
        program: on.program.clone(),
        model: on.model.clone(),
        account: account.map(str::to_string),
    }
}

/// Keeps what a start of the fork of this number runs on beside its stream, so that what a fork the engine ended before
/// recording it took can be told apart as other spend is. A file that cannot be written leaves that not known.
async fn keep_ran_as(base: &Path, n: usize, on: &RanAs) {
    let file = base.with_extension(format!("fork.{n}.on.json"));
    // default: a name and two strings always serialize.
    let text = serde_json::to_vec(on).unwrap_or_default();
    if let Err(lost) = write_kept(&file, &text).await {
        engine_log::say!("what the fork {n} runs on was not kept: {}", lost.why);
    }
}

/// What [`keep_ran_as`] kept for the fork of this number; none where no file says it.
async fn kept_ran_as(base: &Path, n: usize) -> Option<RanAs> {
    let text = tokio::fs::read(base.with_extension(format!("fork.{n}.on.json")))
        .await
        // default: a file that is not there or cannot be read leaves what the fork ran on not known.
        .ok()?;
    // default: a file that does not parse leaves what the fork ran on not known.
    serde_json::from_slice(&text).ok()
}

/// Why a session's command line cannot be made: no round of it ran, or what it began with was not kept, with why.
enum NoLine {
    Round,
    System(String),
}

impl Inner {
    /// The command line of the session of this number of the line in the work, as [`SessionLine`] says: the line of
    /// each run's cell as `line_of` tells it, of the version the work is on, and whether the line's agents only read.
    #[allow(clippy::too_many_arguments)]
    fn session_line(
        &self,
        line_of: &dyn Fn(&CellId) -> Option<String>,
        reads_only: bool,
        work: &Work,
        number: WorkNumber,
        line: &str,
        of_session: u32,
        of: &Of,
    ) -> Result<SessionLine, NoLine> {
        let line_of_run = |run: RunId| {
            let cell = work.records.started.iter().find(|s| s.run == run).map(|s| &s.cell);
            cell.and_then(line_of)
        };
        let in_session = |r: &&work::Ran| {
            let at = work::sessions::start(work, r.run, r.round);
            line_of_run(r.run).as_deref() == Some(line) && work::sessions::number_at(work, line, at) == of_session
        };
        let last = (work.ran.iter().rev()).find(in_session).ok_or(NoLine::Round)?;
        let session = session::session(self.installation, number, line, of_session);
        self.session_command(reads_only, number, session, last, of, || {
            work::sessions::said_id(
                work,
                line,
                |run, _| line_of_run(run).as_deref() == Some(line),
                of_session,
            )
            .map(str::to_string)
        })
    }

    /// Makes a session's command line with the account, model, and reported session ID supplied by its caller.
    fn session_command(
        &self,
        reads_only: bool,
        number: WorkNumber,
        session: Uuid,
        last: &work::Ran,
        of: &Of,
        reported: impl FnOnce() -> Option<String>,
    ) -> Result<SessionLine, NoLine> {
        let using = self.using(&last.on.program).map_err(NoLine::System)?;
        let began = |what| {
            let at = system::kept_at(&self.data, session, what);
            std::fs::read_to_string(&at)
                // default: `file_name().unwrap_or_default()` only shapes a name inside the error saying the kept file
                // cannot be read.
                .map_err(|e| NoLine::System(format!("{}: {e}", at.file_name().unwrap_or_default().to_string_lossy())))
        };
        let refused = permissions::refused_commands(&of.beside, &of.declared().declaration, &self.commands());
        let worktree = git::place(&self.data, &git::tag(&self.installation), number).dir;
        Ok(SessionLine {
            id: match using.program.naming() {
                program::Naming::Engine => Some(session.to_string()),
                program::Naming::Program => reported(),
            },
            run: last.run,
            number: last.round,
            on: last.on.clone(),
            system: began(system::Begun::System)?,
            form: began(system::Begun::Form)?,
            permissions: Permissions::of(
                reads_only,
                &of.beside.allowed.may,
                &worktree,
                &self.work_temp(number),
                &refused,
            ),
            guard: self.guard(of, reads_only),
        })
    }

    /// What a fork of the session needs and would be refused for, found without starting a program or writing
    /// anything: [`Inner::fork`] goes on from it and [`Inner::preview`] stops at it. `trial` is the message an isolated
    /// trial begins at, and `into` the block the fork writes its answer in, none where the fork is only looked at.
    async fn ready<'a>(
        &self,
        fork: &'a Fork,
        of: &Of,
        (origin, last): (&driver::history::ForkOrigin, &work::Ran),
        trial: Option<&str>,
        into: Option<&str>,
    ) -> Result<Ready<'a>, ForkFailed> {
        let line = &origin.line;
        let no_session = |why| ForkFailed::before_start(why, ForkPreparation::SessionUnavailable);
        let refused = |why: String, problem| ForkFailed::before_start(why, problem);
        let session = session::session(self.installation, fork.work, line, origin.session);
        let made = self
            .session_command(fork.reads_only, fork.work, session, last, of, || {
                origin.session_id.clone()
            })
            .map_err(|no| {
                no_session(match no {
                    NoLine::Round => "No round of the session ran.".to_string(),
                    NoLine::System(why) => format!("What the session began with was not kept: {why}."),
                })
            })?;
        if made.id.as_deref().is_none_or(|id| id.trim().is_empty()) {
            return Err(ForkFailed::before_start(
                "The agents' program did not report an ID for the requested session.",
                ForkPreparation::SessionIdUnavailable,
            ));
        }
        let using = self.using(&made.on.program).map_err(no_session)?;
        // The account the session's last try ran under, whose cache holds it; else the one in use, which it says: that
        // one was removed, the try ran under none, or that one is at its usage limit, which has not reset. With none in
        // use, no token can be given and nothing is run.
        let now = (self.clock.now()).map_err(|why| format!("The time cannot be read: {why}."))?;
        let (account, instead) = fork.accounts.first(now);
        // An item pinned to an account that was removed runs under that account alone: no other would serve, whichever
        // is in use, so the fork says so and not that none is in use.
        if account.is_none()
            && let Some(pin) = &fork.item.account
        {
            return Err(refused(
                format!(
                    "The item is pinned to the account `{}`, which was removed, and its work runs under that account \
                     alone: no fork of its session can be run.",
                    pin.account
                ),
                ForkPreparation::PinnedAccountRemoved,
            ));
        }
        // A session another program made is that program's: the program the fork's account was added for can neither
        // read it nor go on in it. With no account, the fork fails below, as no token can be given.
        if let Some(account) = account
            && made.on.program != account.program
        {
            let removed = match &instead {
                Some(Instead::Removed(name)) => format!(" The account the session ran under, `{name}`, was removed."),
                _ => String::new(),
            };
            return Err(refused(
                format!(
                    "The session was made by the agents' program {}, and the account the fork runs under was added for \
                     {}: no fork of it can be run.{removed}",
                    made.on.program, account.program
                ),
                ForkPreparation::OtherProgramSession,
            ));
        }
        // The fork writes its answer in a block of the return its session had, which holds a text.
        let texts = text_blocks(&made.form);
        if let Some(into) = into
            && !texts.iter().any(|block| block == into)
        {
            return Err(ForkFailed::before_start(
                format!(
                    "`{into}` is no block of the return the session had that holds a text. The blocks that do: {}.",
                    texts.iter().map(|b| format!("`{b}`")).collect::<Vec<_>>().join(", ")
                ),
                ForkPreparation::InvalidDestination { blocks: texts },
            ));
        }
        let until = origin.first_later;
        // Where the session went on past the round, or the work has not ended and rounds and pings of the line may come
        // while the fork runs, the fork begins at the round's last message, which what is written after it does not
        // change; what keeps it from that is found before anything is written. Where nothing went on, the work has
        // ended and the program can name no earlier message or the round names none, it begins at the session's end.
        let forks_early = using.program.forks_at_earlier_round();
        let begins = if let Some(message) = trial {
            Some(message.to_string())
        } else {
            match (until, forks_early, fork.ended) {
                (None, false, _) | (None, true, true) => None,
                (Some(_), false, _) => {
                    let (run, round, program) = (fork.run, fork.round, using.program.name());
                    let state = match origin.last_refused {
                        Some(LastRefusal::UnderWay) => {
                            " That round is under way, so no round of the session can be forked now."
                        }
                        Some(LastRefusal::Flagged) => {
                            " The service's safety check flagged that round, so no round of the session can be forked \
                             now."
                        }
                        None => "",
                    };
                    return Err(ForkFailed::before_start(
                        format!(
                            "The engine recorded a later attempt for the same session after run {} round {round}. \
                             The agents' program {program} can fork only at the session's end, which is round {} of \
                             run {}.{state}",
                            run.0, last.round, last.run.0,
                        ),
                        ForkPreparation::EarlierRoundUnsupported {
                            program: program.to_string(),
                            run,
                            round,
                            last: (last.run, last.round),
                            last_refused: origin.last_refused,
                        },
                    ));
                }
                (until, true, _) => {
                    // Compaction keeps the earlier messages, but a session the program lost holds none of them.
                    if origin.lost {
                        let (run, round) = (fork.run.0, fork.round);
                        return Err(refused(
                            format!(
                                "The session was begun again after run {run} round {round}, the agents' program having \
                                 lost it: no fork can begin at that round's end."
                            ),
                            ForkPreparation::SessionLost,
                        ));
                    }
                    let base = kept::base(&self.data, fork.work, fork.run, fork.round);
                    match (
                        last_message_of(&base, using.program.as_ref())
                            .await
                            .map_err(no_session)?,
                        until,
                    ) {
                        (Some(message), _) => Some(message),
                        (None, Some(_)) => {
                            return Err(refused(
                                "The session went on past the round, and no stream of the round's tries names a \
                                 message of it: no fork can begin at its end."
                                    .to_string(),
                                ForkPreparation::NoMessage,
                            ));
                        }
                        (None, None) => None,
                    }
                }
            }
        };
        // A fork that begins at the session's end holds the line, so that no round or ping writes to the session
        // beside it, to its end; with a round or a ping under way, it is refused. One that begins at a message holds
        // nothing of it.
        let _line = match begins {
            Some(_) => None,
            None => Some(self.lock(fork.work, line).try_lock_owned().map_err(|_| {
                ForkFailed::before_start(
                    format!(
                        "A round or a ping of the line {line} of {} is under way, and this fork can begin only at the \
                     session's end: ask it once they have ended.",
                        fork.work
                    ),
                    ForkPreparation::SessionBusy,
                )
            })?),
        };
        let place = git::place(&self.data, &git::tag(&self.installation), fork.work);
        if trial.is_none() && !place.dir.exists() && !fork.ended {
            return Err(ForkFailed::before_start(
                format!("{} has not ended, and its worktree is not there.", fork.work),
                ForkPreparation::WorktreeUnavailable,
            ));
        }
        Ok(Ready {
            made,
            using,
            now,
            account,
            instead,
            begins,
            _line,
            place,
        })
    }

    /// What a fork of the round would find now ([`Rounds::preview`]): the fork's own checks and facts, up to the point
    /// where it would read a credential or write anything.
    async fn preview(&self, fork: &Fork, reports: &driver::prices::ForkPrices) -> Result<ForkPreview, ForkFailed> {
        let no_session = |why| ForkFailed::before_start(why, ForkPreparation::SessionUnavailable);
        let of = self.of(&fork.item)?;
        let origin = fork
            .origin
            .as_ref()
            .ok_or_else(|| no_session("The round's cell runs in no session.".to_string()))?;
        let last = origin
            .last
            .as_ref()
            .ok_or_else(|| no_session("No round of the session ran.".to_string()))?;
        let Ready {
            made,
            using,
            now,
            account,
            instead,
            ..
        } = self.ready(fork, &of, (origin, last), None, None).await?;
        // The fork gives its program a credential of this account, and has none to give without it.
        if account.is_none() {
            let why = of.beside.cost.check.no_account.clone();
            return Err(ForkFailed::before_start(why, ForkPreparation::CredentialUnavailable));
        }
        let life = using.program.cache_ms();
        let when = cache_read_at(origin, life);
        // A fork of the session since its last return may have read the prompt anew, under whichever account it ran.
        let forked_since = (origin.forked_at.zip(life)).is_some_and(|(at, life)| now.0.saturating_sub(at.0) <= life);
        // The account the session ran under, where the fork runs under another with no reason said for it: the item was
        // pinned to another since.
        let left = (last.on.account.as_ref()).filter(|&ran| account.is_some_and(|account| account.name != *ran));
        let cache = match (instead, left, when, life) {
            // The session's account is another than the one the fork runs under, and each account keeps its own cache.
            (Some(Instead::Removed(account)), ..) => PreviewCache::Removed(account),
            (Some(Instead::AtLimit(account)), ..) => PreviewCache::AtLimit(account),
            (_, Some(ran), ..) => PreviewCache::Pinned(ran.clone()),
            (None, None, Some(when), Some(life)) if now.0.saturating_sub(when) <= life => PreviewCache::Alive,
            // Past its time no account's cache holds it. Within it, where the session ran under no account, which
            // account's cache holds it is not known.
            (_, None, Some(when), Some(life)) if now.0.saturating_sub(when) > life && !forked_since => {
                PreviewCache::Expired((now.0 - when - life) / 60_000)
            }
            _ => PreviewCache::Unknown,
        };
        let model = crate::settings::model_id(self.programs.registered(), &made.on.program, &made.on.model);
        let shape = crate::settings::shape(using.program.price_shape());
        let prices = (self.given_prices(using.program.as_ref()))
            // default: a program that is priced by no table of its own is priced from its work's reports, which may give
            // none.
            .unwrap_or_else(|| reports.learned_for(using.program.name(), [model.as_str()], &shape));
        let estimate = prices
            .get(&(using.program.name().to_string(), model))
            .zip(origin.held)
            .map(|(prices, held)| {
                let messages = using.program.fork_messages();
                let (low, high) = crate::cost::fork_estimate(prices, using.program.price_shape(), held, messages);
                match cache {
                    PreviewCache::Expired(_) => (high, high),
                    PreviewCache::Removed(_) | PreviewCache::AtLimit(_) | PreviewCache::Pinned(_) if !forked_since => {
                        (high, high)
                    }
                    PreviewCache::Removed(_)
                    | PreviewCache::AtLimit(_)
                    | PreviewCache::Pinned(_)
                    | PreviewCache::Alive
                    | PreviewCache::Unknown => (low, high),
                }
            });
        Ok(ForkPreview {
            round: (fork.run, fork.round),
            held: origin.held,
            cache,
            estimate,
            blocks: text_blocks(&made.form),
        })
    }

    /// Asks a fork of the session the fork's round ran in its question ([`Rounds::fork`]): on the command line of that
    /// session's last round, forked ([`cli::forked`]), begun at the round's last message where the session went on past
    /// it or the work has not ended, or at the session's end where the program can fork only there or names no
    /// message; refused where the session went on and it cannot begin at the round's end; in the work's worktree, or,
    /// where the work has ended and its worktree is gone, a checkout of its kept branch made at the worktree's place
    /// and taken away after. It takes its turn among the forks of its work's line first, held to its end, and waits
    /// for it where another fork of the line is under way, unless whoever asked gives it up. A fork begun at a
    /// message reads nothing a round or a ping writes after it, and holds nothing of the line, so the line's rounds and
    /// pings run beside it; one begun at the session's end holds the line, so that none runs beside it, and is refused
    /// where one is under way. The fork refuses every tool but the return, and so leaves what the work's other lines
    /// run in the worktree as it is. What the fork was told, its stream and its answer are kept beside the round's, its
    /// hooks' files are its own and taken away after.
    async fn fork(&self, fork: &Fork) -> Result<Forked, ForkFailed> {
        let no_session = |why| ForkFailed::before_start(why, ForkPreparation::SessionUnavailable);
        let of = self.of(&fork.item)?;
        let origin = fork
            .origin
            .as_ref()
            .ok_or_else(|| no_session("The round's cell runs in no session.".to_string()))?;
        let line = &origin.line;
        // The forks of the line one after another, so that the first of a round's forks writes the session into the
        // cache for the rest to read and no two take the same number; one whose asker gives it up while it waits
        // begins nothing.
        let turn = {
            let waiting = self.fork_lock(fork.work, line).lock_owned();
            tokio::select! {
                turn = waiting => turn,
                () = given_up(fork.cut.clone()) => return Err(ForkFailed::before_start(
                    "The fork was given up before its turn.", ForkPreparation::GivenUp,
                )),
            }
        };
        // Held until the fork has ended, and what it stood in is taken away.
        let mut holding = Some(turn);
        let last = origin
            .last
            .as_ref()
            .ok_or_else(|| no_session("No round of the session ran.".to_string()))?;
        let mut trial = match &fork.tree_trial {
            Some(trial) => Some(self.tree_trial_source(fork, trial, origin, last, &of).await?),
            None => None,
        };
        // default: an ordinary fork keeps the session's recorded last attempt.
        let last = trial.as_ref().map_or(last, |trial| &trial.ran);
        let Ready {
            mut made,
            using,
            now,
            mut account,
            mut instead,
            begins,
            _line,
            place,
        } = self
            .ready(
                fork,
                &of,
                (origin, last),
                trial.as_ref().map(|trial| trial.message.as_str()),
                // A resent message's fork writes no answer into a block.
                fork.resend.is_none().then_some(fork.into.as_str()),
            )
            .await?;
        // A resent message is read here, before anything is spent on it.
        let sent = match &fork.resend {
            Some(resend) => {
                made.on.model = resend.model.clone();
                made.on.effort = resend.effort.clone();
                Some(self.resent_message(fork.work, resend).await?)
            }
            None => None,
        };
        let no_account = &of.beside.cost.check.no_account;
        let credential = account::credential_of(&self.tokens, account, no_account)
            .await
            .map_err(|why| ForkFailed::before_start(why, ForkPreparation::CredentialUnavailable))?;
        // What stands in for an ended work's worktree, which is let go, is a checkout
        // with no branch, taken away after: one made now, or one an earlier fork could not take away. The work's own
        // worktree, on its branch, is left to the work's end.
        let checkout = |why| ForkFailed::before_start(why, ForkPreparation::WorktreeUnavailable);
        // The forks of an ended work stand in at the one place of its worktree, whatever their lines, so that one at a
        // time looks there, makes what stands in, runs in it and takes it away. Taken after the line's turn, and by no
        // one who then waits for a turn.
        let mut stand_in = None;
        if trial.is_none() && fork.ended {
            let at_place = {
                let waiting = self.place_lock(fork.work).lock_owned();
                tokio::select! {
                    at_place = waiting => at_place,
                    () = given_up(fork.cut.clone()) => return Err(ForkFailed::before_start(
                        "The fork was given up before its turn.", ForkPreparation::GivenUp,
                    )),
                }
            };
            let held = tokio::select! {
                held = of.repository.lock() => held,
                () = given_up(fork.cut.clone()) => return Err(ForkFailed::before_start(
                    "The fork was given up before its turn.", ForkPreparation::GivenUp,
                )),
            };
            // The work's temporary directory, which its end removed, is made again for this fork, and taken away with
            // what stands in, so that an ended work is left none.
            stand_in = Some(StandIn {
                project: (*of.project()).clone(),
                repository: of.repository.clone(),
                place: place.clone(),
                temp: self.work_temp(fork.work),
                work: fork.work,
                holding: Some((holding.take(), at_place)),
                gone: false,
            });
            git::configuration(&of.project(), &place).await.map_err(checkout)?;
            // A worktree of an ended work whose checkout was cut is no worktree to run in: it is taken away, and a
            // checkout is made in its place. The worktree of a work that goes on was made whole by its start.
            git::clear_unfinished(&of.project(), &place.dir)
                .await
                .map_err(checkout)?;
            if !place.dir.exists() {
                git::stand_in(&of.project(), &place, held).await.map_err(|why| {
                    checkout(format!(
                        "The work's worktree is gone, and its branch could not stand in: {why}"
                    ))
                })?;
            }
        }
        // The round's message named the files that hold its results whole. Restore the cut results the work held
        // when the fork was requested. A result of `version` needs the compiled flow, which the fork is not given.
        if trial.is_none() {
            let files = tools::files_dir(&self.temp, &git::tag(&self.installation), fork.work);
            tools::keep_fork_results(&fork.results, &of.beside.tools, &files).await?;
        }
        // At the session's end the last return or successful ping refreshed the cache. At an earlier round the
        // next call could read that prompt only if the cache still held it.
        let life = using.program.cache_ms();
        let when = cache_read_at(origin, life);
        // As the session stood when the fork began, by the time read before it ran.
        let expired = match (when, life) {
            (Some(when), Some(life)) if now.0.saturating_sub(when) > life => Some((now.0 - when - life) / 60_000),
            _ => None,
        };
        if let Some(source) = trial.as_mut() {
            source.expired = expired;
        }
        let mut prices = None;
        let mut asked = self
            .forked(
                fork,
                &made,
                (begins.as_deref(), sent.as_deref()),
                (&place.dir, &credential, account::named(account)),
                trial.as_ref(),
                &mut prices,
            )
            .await;
        // Its session's account at a usage limit the engine did not know of: once more under the one in use, which it
        // says, what the first cost and left counted with what the second does.
        if let Some(fallback) = &fork.accounts.fallback
            && instead.is_none()
            && let Err(Unforked {
                limited: true,
                failed: first,
                ..
            }) = asked
        {
            let credential = account::credential_of(&self.tokens, Some(fallback), no_account).await;
            instead = account.map(|account| Instead::AtLimit(account.name.clone()));
            account = Some(fallback);
            asked = match credential {
                Ok(credential) => {
                    self.forked(
                        fork,
                        &made,
                        (begins.as_deref(), sent.as_deref()),
                        (&place.dir, &credential, account::named(account)),
                        trial.as_ref(),
                        &mut prices,
                    )
                    .await
                }
                Err(why) => Err(ForkFailed::before_start(why, ForkPreparation::CredentialUnavailable).into()),
            };
            asked = after_failed_fork(*first, asked);
        }
        if let Some(stand_in) = stand_in.as_mut() {
            stand_in.take_away().await;
        }
        let on = Some(ran_as(&made.on, account::named(account)));
        let Forking {
            answer,
            text,
            diagnostic,
            took,
            first,
            kept,
            usage,
            left,
        } = asked.map_err(|unforked| *unforked.failed)?;
        Ok(Forked {
            into: fork.into.clone(),
            answer,
            text,
            diagnostic,
            took,
            read: first.read,
            first_context: first.whole,
            compacted_first: first.compacted,
            held: origin.held,
            expired,
            round: (fork.run, fork.round),
            kept: kept.display().to_string(),
            account_addition: account.and_then(|account| account.addition),
            // default: a fork that ran on no account names none.
            account: account.map(|account| account.name.clone()).unwrap_or_default(),
            instead,
            usage,
            left,
            on,
        })
    }

    /// The message the last try of the round to be resent was told, as it was kept, with its named sections replaced.
    async fn resent_message(&self, work: WorkNumber, resend: &service::ForkResend) -> Result<String, ForkFailed> {
        let refused = |why: String, problem| ForkFailed::before_start(why, ForkPreparation::Resend(problem));
        let missing = |why: String| refused(why, ResendProblem::NoMessage);
        let (run, round) = (resend.run.0, resend.round);
        let base = kept::base(&self.data, work, resend.run, round);
        let (next, ..) = attempt(&base).await.map_err(missing)?;
        if next == 1 {
            return Err(missing(format!("No message of round {round} of run {run} was kept.")));
        }
        let at = kept::at(&base, next - 1).0;
        let size = tokio::fs::metadata(&at)
            .await
            .map_err(|e| {
                missing(format!(
                    "The message of round {round} of run {run} cannot be read: {e}."
                ))
            })?
            .len();
        if size > kept::BOUNDS.message {
            return Err(missing(format!(
                "The message of round {round} of run {run} is longer than is read whole."
            )));
        }
        let message = tokio::fs::read_to_string(&at).await.map_err(|e| {
            missing(format!(
                "The message of round {round} of run {run} cannot be read: {e}."
            ))
        })?;
        let Some(words) = &resend.words else {
            return Ok(message);
        };
        context::resend::replace(&message, words, &resend.replacements).map_err(|no| {
            let why = no.to_string();
            let problem = match no {
                context::resend::Unreplaced::Missing { block, shown } => ResendProblem::SectionMissing { block, shown },
                context::resend::Unreplaced::Several { block, shown } => ResendProblem::SectionSeveral { block, shown },
                context::resend::Unreplaced::Twice { block, shown } => ResendProblem::SectionTwice { block, shown },
            };
            refused(why, problem)
        })
    }

    /// Runs the fork's program in this directory on the session's command line, forked, begun at the message `begins`
    /// names where it names one, given the credential of the account it runs under, which it names, keeping what it was
    /// told, its stream and its answer beside the round's; asks the loop to read the account's usage as each call is made
    /// under it, where the program says none of it in its stream; gives its return, what its program said at its end, what
    /// it cost, what its first call read from the cache, the file its answer is kept in, and what its stream said of the
    /// usage.
    async fn forked(
        &self,
        fork: &Fork,
        made: &SessionLine,
        (begins, sent): (Option<&str>, Option<&str>),
        (dir, credential, under): (&Path, &Credential, Option<&str>),
        trial: Option<&tree_trial::Source>,
        prices: &mut Option<driver::prices::ForkPrices>,
    ) -> Result<Forking, Unforked> {
        if let Some(trial) = trial {
            return self
                .run_tree_trial(fork, made, trial, (credential, under), prices)
                .await;
        }
        let using = self.using(&made.on.program)?;
        let base = kept::base(&self.data, fork.work, fork.run, fork.round);
        // default: a base path always has a file name, which only shapes the names of the files beside it.
        let name = base.file_name().unwrap_or_default().to_string_lossy().to_string();
        let n = (1..)
            .find(|n| !base.with_file_name(format!("{name}.fork.{n}.message.md")).exists())
            // default: the range is endless, so a free number is always found.
            .unwrap_or(1);
        // The first start of the fork is recorded before its program runs: a fork the engine ends before it records what
        // it took is found as the engine starts again, by this record and the files it names. The loop refuses it while
        // the engine is to stop. Another start of the same fork, under another account, is of the same record.
        let prices = match prices {
            Some(prices) => prices,
            None => prices.insert(fork.teller.begins(fork.run, fork.round, n).await?),
        };
        let at = |what: &str| base.with_file_name(format!("{name}.fork.{n}.{what}"));
        if let Some(parent) = base.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| KeptFailed::of(parent, &e))
                .map_err(KeptFailed::before_start(ForkFile::Directory))?;
        }
        let compacted = at("compacted");
        let words = Words {
            waiting: at("words.json"),
            given: at("given"),
        };
        let calls_at = at("calls");
        let of = self.of(&fork.item)?;
        // A resent message is sent alone, as it was. A question is sent after the fork's first message, and with where
        // the answer is written after it.
        let (first, question) = match sent {
            Some(sent) => (None, sent.to_string()),
            None => (
                Some(of.beside.cost.fork.first.as_str()),
                format!(
                    "{}\n\n{} {}",
                    fork.question,
                    flow::agents::fill(&of.beside.cost.fork.into, &[("block", fork.into.as_str())]),
                    of.beside.cost.fork.no_tools
                ),
            ),
        };
        write_kept(&at("message.md"), question.as_bytes())
            .await
            .map_err(KeptFailed::before_start(ForkFile::Question))?;
        let on = ran_as(&made.on, under);
        keep_ran_as(&base, n, &on).await;
        // The stream is kept as it comes, so that what a fork the engine ended on took is read from it.
        write_kept(&at("stream.jsonl"), b"")
            .await
            .map_err(KeptFailed::before_start(ForkFile::Stream))?;
        let round = RoundStart {
            model: &made.on.model,
            effort: made.on.effort.as_deref(),
            system: &made.system,
            form: &made.form,
            permissions: &made.permissions,
            guard: &made.guard,
            hooks: &cli::hooks(&compacted, &words, &calls_at, ""),
            dir: &at("files"),
            compact_at: using.program.deferred_compaction(),
            session: made.id.as_deref(),
            begin: Begin::Resume,
            message: "",
        };
        let start = using.program.fork(&round, begins, first, &question);
        write_files_kept(&start.files)
            .await
            .map_err(KeptFailed::before_start(ForkFile::StartFiles))?;
        let temp = (self.made_temp(fork.work).await)
            .map_err(|why| ForkFailed::before_start(why, ForkPreparation::WorktreeUnavailable))?;
        let command = self.started(
            Purpose::Round(&using.command),
            &using,
            &start,
            dir,
            &of,
            credential,
            &temp,
            &[],
        );
        let messages = start.messages;
        let mut stream = cli::Stream::of(&using.program);
        let mut lines = Lines::of(&at("stream.jsonl")).map_err(KeptFailed::before_start(ForkFile::Stream))?;
        // The lines a hook appends for the calls come in the order they were made, before the program's own after
        // them ([`Keeping::calls_in`]).
        let mut calls = Tail::of(&calls_at);
        let take = |line: &[u8], stream: &mut cli::Stream, lines: &mut Lines| {
            // Keep the original bytes, including malformed lines.
            stream.line(line);
            lines.push(line);
        };
        // A calls file that cannot be read fails the fork, as it fails a round's try, since the calls it holds would go
        // uncounted: why, the first time.
        let mut unreadable = None;
        let mut calls_in =
            |stream: &mut cli::Stream, lines: &mut Lines, unreadable: &mut Option<KeptFailed>| match calls.lines() {
                Ok(calls) => calls.iter().for_each(|call| take(call, stream, lines)),
                Err(e) => {
                    unreadable.get_or_insert_with(|| KeptFailed::of(&calls_at, &e));
                }
            };
        // A program its stream says will not end by itself is stopped, as a round's is.
        let (enough, got_enough) = oneshot::channel();
        let mut enough = Some(enough);
        let mut usage = Vec::new();
        let mut asks = UsageAsks::default();
        let mut each = |line: &[u8]| {
            calls_in(&mut stream, &mut lines, &mut unreadable);
            stream.line_with_usage(line, |said| self.observe_usage(&mut usage, said));
            lines.push(line);
            // The usage of the account changes as calls are made under it, which the loop is asked to read as each comes,
            // under the account this attempt of the fork runs under.
            if let Some(account) = asks.due(&stream, using.program.as_ref(), under) {
                fork.teller.usage_due(account);
            }
            if stream.stopped().is_some()
                && let Some(enough) = enough.take()
            {
                // default: the enough is sent once, and a program that has ended already has dropped its receiver, with
                // nothing left to stop.
                let _ = enough.send(());
            }
        };
        // Told to stop once whoever asked the fork has given the request up.
        let mut cut = crate::held::Stop::told_by(fork.cut.clone());
        let ran = process::streamed(command, Some(start.stdin), None, &mut cut, Some(got_enough), &mut each).await;
        calls_in(&mut stream, &mut lines, &mut unreadable);
        if let Some(account) = asks.due(&stream, using.program.as_ref(), under) {
            fork.teller.usage_due(account);
        }
        stream.learned = self.fork_prices(using.program.as_ref(), prices, &stream);
        for file in [&compacted, &words.waiting, &calls_at] {
            // default: the files are taken away after the fork, and one that is not there is what is wanted.
            let _ = tokio::fs::remove_file(file).await;
        }
        let saved = write_kept(&at("stream.jsonl"), &lines.bytes).await;
        let took = |stream: &cli::Stream| {
            let known = stream.fork_took();
            if unreadable.is_some() {
                Some(Took {
                    unpriced: true,
                    uncounted: true,
                    // default: a stream that holds nothing known took nothing known, and `unpriced` says that the
                    // calls file that could not be read may have held more.
                    ..known.unwrap_or(Took::NOTHING)
                })
            } else {
                known
            }
        };
        let question_calls = stream
            .message_calls(messages)
            .filter(|reported| *reported || unreadable.is_none());
        let diagnostic = |end, problem| {
            ForkDiagnostic::started(ForkProgress {
                end,
                question_calls,
                problem,
            })
        };
        let failed = |why, end, problem, took, left| ForkFailed {
            why,
            diagnostic: Box::new(diagnostic(end, problem)),
            took,
            left,
            on: Some(Box::new(on.clone())),
        };
        let (status, stderr, left) = match ran {
            Ok(Ran::Ended {
                status, stderr, left, ..
            }) => (status, stderr, left),
            Ok(Ran::Stopped) => {
                let (why, kind) = match stream.stopped() {
                    Some((kind, said)) => (
                        flow::agents::fill(&of.beside.cost.program.stopped, &[("said", said.as_str())]),
                        Some(*kind),
                    ),
                    None => (
                        "The fork's program was stopped before it ended: whoever asked it gave the request up."
                            .to_string(),
                        None,
                    ),
                };
                return Err(Unforked {
                    limited: kind == Some(Failure::UsageLimit),
                    failed: failed(why, ForkEnd::Stopped, kind.map(ForkProblem::Reported), took(&stream), 0).into(),
                });
            }
            Err(process::RunFailed {
                why,
                at: process::RunFailure::Spawn,
            }) => {
                return Err(ForkFailed::before_start(why, ForkPreparation::SpawnFailed).into());
            }
            Err(process::RunFailed { why, at }) => {
                let end = match at {
                    process::RunFailure::Starting => ForkEnd::StoppedAsItBegan,
                    _ => ForkEnd::ProcessIo,
                };
                return Err(failed(why, end, None, took(&stream), 0).into());
            }
        };
        if let Err(lost) = saved {
            return Err(failed(lost.why.clone(), lost.ends(ForkFile::Stream), None, took(&stream), left).into());
        }
        if let Some(lost) = &unreadable {
            return Err(failed(lost.why.clone(), lost.ends(ForkFile::Calls), None, took(&stream), left).into());
        }
        let words = &of.beside.cost.program;
        let read = stream.read(words);
        let stderr = String::from_utf8_lossy(&stderr);
        let stderr_tail = || process::tail(stderr.trim().as_bytes());
        let ended = || process::ended(words, &using.command, status, &stderr_tail());
        let classify_result = |stream: &cli::Stream, no: &cli::NoResult| {
            let tail;
            let report = if stream.has_result() {
                no.report.as_str()
            } else {
                tail = stderr_tail();
                &tail
            };
            failure::classified(report, &no.said, no.spent.as_ref(), using.program.as_ref())
        };
        // The question is the last of the messages the start gives: a stream that holds fewer results than the start
        // gives messages holds no answer to it, the last result it holds answering an earlier message.
        let results = stream.results();
        if results < messages {
            let mut why = format!(
                "The fork's question was not answered: its program ended {results} of the fork's {messages} messages",
            );
            if !status.success() {
                why = format!("{why}; {}", ended());
            }
            // The last result can still inform the existing retry rule, even if it belongs to the opening message.
            let (reported, policy) = read
                .as_ref()
                .err()
                // default: a last result that gave a return reports no failure, and the retry rule then sees an
                // ordinary one rather than a usage limit.
                .map_or((None, Failure::Other), |no| classify_result(&stream, no));
            let limited = policy == Failure::UsageLimit;
            let opening_problem = || {
                let reported = if stream.has_result() {
                    reported
                } else {
                    stream
                        .previous_message_failure()
                        .and_then(|(report, said)| failure::classified(&report, &said, None, using.program.as_ref()).0)
                };
                reported.map(ForkProblem::OpeningReported)
            };
            let problem = if stream.refused(Begin::Resume, &stderr) {
                Some(ForkProblem::SessionUnavailable)
            } else {
                stream
                    .unfinished_failure()
                    .and_then(|(report, said)| failure::classified(report, &said, None, using.program.as_ref()).0)
                    .or_else(|| {
                        if status.success() {
                            None
                        } else {
                            failure::classified(
                                &stderr_tail(),
                                &program::Fields::default(),
                                None,
                                using.program.as_ref(),
                            )
                            .0
                        }
                    })
                    .map(fork_problem)
                    .or_else(opening_problem)
            };
            return Err(Unforked {
                limited,
                failed: failed(
                    format!("{why}."),
                    ForkEnd::Incomplete {
                        ended: results,
                        expected: messages,
                    },
                    problem,
                    took(&stream),
                    left,
                )
                .into(),
            });
        }
        let first = FirstCall {
            read: stream.own.first.map(|(read, _)| read),
            whole: stream.own.first.map(|(_, whole)| whole),
            compacted: stream.own.compacted_first,
        };
        // The command line keeps the program's own text even when the tool will report a failure.
        // default: a program that printed no text of its own is kept with an empty text, which says it printed none.
        let text = stream.answer().unwrap_or_default();
        let (answer, took, end, problem) = match read {
            Ok(read) => (
                Some(read.structured.to_string()),
                // default: a spend that cannot be told from a stream that gave an answer is not known, never nothing.
                stream.fork_took().unwrap_or_else(Took::not_known),
                ForkEnd::Returned,
                None,
            ),
            Err(no) => {
                let end = match no.kind {
                    NoReturnKind::MissingResult | NoReturnKind::MissingReturn if text.trim().is_empty() => {
                        ForkEnd::MissingReturn
                    }
                    NoReturnKind::MissingResult | NoReturnKind::MissingReturn => ForkEnd::PlainText,
                    NoReturnKind::Unreadable => ForkEnd::UnreadableReturn,
                    NoReturnKind::ProgramError => ForkEnd::ProgramError,
                };
                let (reported, policy) = classify_result(&stream, &no);
                let limited = policy == Failure::UsageLimit;
                let problem = if stream.refused(Begin::Resume, &stderr) {
                    Some(ForkProblem::SessionUnavailable)
                } else {
                    reported.map(fork_problem)
                };
                let took = took(&stream);
                if text.is_empty() {
                    let mut why = no.why.trim_end_matches('.').to_string();
                    if !status.success() {
                        why = format!("{why}; {}", ended());
                    }
                    return Err(Unforked {
                        limited,
                        failed: failed(
                            flow::agents::sentence(&format!("The fork wrote no answer: {why}")),
                            end,
                            problem,
                            took,
                            left,
                        )
                        .into(),
                    });
                }
                // default: a spend that cannot be told from a stream that ended its messages is not known, never nothing.
                (None, took.unwrap_or_else(Took::not_known), end, problem)
            }
        };
        let kept = at("answer");
        // default: where the program gave no structured answer, its text is what is kept as the answer.
        write_kept(&kept, answer.as_deref().unwrap_or(&text).as_bytes())
            .await
            .map_err(|lost| failed(lost.why.clone(), lost.ends(ForkFile::Answer), problem, Some(took), left))?;
        Ok(Forking {
            answer,
            text,
            diagnostic: diagnostic(end, problem),
            took,
            first,
            kept,
            usage,
            left,
        })
    }
}

fn fork_problem(reported: Failure) -> ForkProblem {
    match reported {
        Failure::CannotRun => ForkProblem::AuthenticationRejected,
        kind => ForkProblem::Reported(kind),
    }
}

/// Why a fork's program gave no answer, and whether it met the usage limit of the account it ran under.
struct Unforked {
    failed: Box<ForkFailed>,
    limited: bool,
}

impl From<String> for Unforked {
    fn from(why: String) -> Self {
        Unforked {
            failed: Box::new(ForkFailed::from(why)),
            limited: false,
        }
    }
}

impl From<ForkFailed> for Unforked {
    fn from(failed: ForkFailed) -> Self {
        Unforked {
            failed: Box::new(failed),
            limited: false,
        }
    }
}

/// Add the first attempt's facts and accounting to the retry, which has its own stage and outcome.
fn after_failed_fork(first: ForkFailed, second: Result<Forking, Unforked>) -> Result<Forking, Unforked> {
    fn starts(first: Option<work::fork_tree::Reading>, last: &mut Option<work::fork_tree::Reading>) {
        if let Some(mut first) = first {
            if let Some(last) = last.take() {
                first.starts.extend(last.starts);
            }
            *last = Some(first);
        }
    }
    match second {
        Ok(mut second) => {
            starts(first.diagnostic.reading, &mut second.diagnostic.reading);
            second.diagnostic.earlier = Some(first.diagnostic.attempt);
            if let Some(took) = first.took {
                second.took = plus(took, second.took);
            }
            second.left += first.left;
            Ok(second)
        }
        Err(mut second) => {
            starts(first.diagnostic.reading, &mut second.failed.diagnostic.reading);
            second.failed.diagnostic.earlier = Some(first.diagnostic.attempt);
            second.failed.took = match (first.took, second.failed.took) {
                (Some(a), Some(b)) => Some(plus(a, b)),
                (a, b) => a.or(b),
            };
            second.failed.left += first.left;
            // A retry that started no program leaves the first attempt's start as the last.
            if second.failed.on.is_none() {
                second.failed.on = first.on;
            }
            Err(second)
        }
    }
}

/// What two calls of a program took together: their costs and tokens added, some of the cost not known where some of
/// either's is.
fn plus(first: Took, second: Took) -> Took {
    Took {
        usd_micros: first.usd_micros + second.usd_micros,
        unpriced: first.unpriced || second.unpriced,
        uncounted: first.uncounted || second.uncounted,
        uncached_tokens: first.uncached_tokens + second.uncached_tokens,
        cache_written_tokens: match (first.cache_written_tokens, second.cache_written_tokens) {
            (Some(a), Some(b)) => Some(a + b),
            _ => None,
        },
        cache_written_long_tokens: (first.cache_written_long_tokens)
            .zip(second.cache_written_long_tokens)
            .map(|(a, b)| a + b),
        cached_tokens: first.cached_tokens + second.cached_tokens,
        output_tokens: first.output_tokens + second.output_tokens,
    }
}

/// A fork's first call to the model, as its stream tells it.
struct FirstCall {
    /// What it read from the cache, in tokens, where the stream tells a call.
    read: Option<u64>,
    /// Its whole prompt, in tokens: what it read, what it wrote and what it sent fresh.
    whole: Option<u64>,
    /// Whether the program compacted the session before it, so that the fork went on in a summary.
    compacted: bool,
}

/// What a fork's program came to: its return, what it said at its end, what it cost, its first call, the file its
/// answer is kept in, what its stream said of the usage, where it said anything, and how many processes the program
/// left running in its group as it ended, which were stopped.
struct Forking {
    answer: Option<String>,
    text: String,
    diagnostic: ForkDiagnostic,
    took: Took,
    first: FirstCall,
    kept: PathBuf,
    usage: Vec<(Time, driver::Said)>,
    left: usize,
}

/// What a fork of an ended work stands in: a checkout at its worktree's place and the work's temporary directory,
/// taken away once the fork is done with them, or, where the fork is given up before, as it is dropped; the work held
/// until they are.
struct StandIn {
    project: Project,
    repository: Arc<tokio::sync::Mutex<()>>,
    place: git::Place,
    temp: PathBuf,
    work: WorkNumber,
    /// The fork's turn in its line, and at the work's place.
    holding: Option<Holding>,
    gone: bool,
}

type Holding = (
    Option<tokio::sync::OwnedMutexGuard<()>>,
    tokio::sync::OwnedMutexGuard<()>,
);

impl StandIn {
    /// Takes the checkout away, then lets the work go; given up halfway, its drop takes it away again.
    async fn take_away(&mut self) {
        removed(&self.project, &self.repository, &self.place, &self.temp, self.work).await;
        self.gone = true;
        self.holding = None;
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        if self.gone {
            return;
        }
        // default: with no runtime to take the checkout away in, the checkout stays and the next fork takes it as one
        // an earlier fork could not take away.
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let (project, repository, place, temp, work, holding) = (
            self.project.clone(),
            self.repository.clone(),
            self.place.clone(),
            self.temp.clone(),
            self.work,
            self.holding.take(),
        );
        runtime.spawn(async move {
            removed(&project, &repository, &place, &temp, work).await;
            drop(holding);
        });
    }
}

/// What a run's first round reads of the work's branch as it begins, main taken in, told to the loop as written from
/// outside for the round. The read of the work's head works out merges, which runs the merge drivers the repository's
/// configuration names: the configuration is refused first, but where the take-in made just now found it named
/// nothing (`refused_now`).
pub(crate) async fn read_at_the_start(
    project: &Project,
    place: &git::Place,
    looking: &mut branch::Looking,
    refused_now: bool,
    teller: &Teller,
) -> Result<(), String> {
    if !refused_now && looking.reads_the_branch(false) {
        git::configuration(project, place).await?;
    }
    looking.tell(place, teller, true).await
}

/// What a round's end reads of the work's branch ([`branch::Looking`]): told to the loop as written from outside where the
/// round's line only reads, else handed in. The repository's configuration is refused first wherever the round's end
/// runs git that could run a program it names: the read of the work's head works out merges, which runs its merge
/// drivers, and the look at what the worktree holds uncommitted ([`looks_at_the_end`]) runs its filters, and the
/// round's agent could write the configuration until its round ended.
pub(crate) async fn read_at_the_end(
    project: &Project,
    place: &git::Place,
    looking: &mut branch::Looking,
    reads_only: bool,
    teller: &Teller,
) -> Result<Vec<work::Handed>, String> {
    if !reads_only || looking.reads_the_branch(!reads_only) {
        git::configuration(project, place).await?;
    }
    if reads_only {
        looking.tell(place, teller, false).await.map(|()| Vec::new())
    } else {
        looking.handed_in(place).await
    }
}

/// Why a return says the work changes each file of a kind, by the file's path.
type Reasons<'r> = &'r BTreeMap<String, String>;

/// A round that ended where its branch could not be read: it fails, since what the branch holds is not nothing, and a
/// return taken with nothing handed in would lose what the round committed.
fn branch_unreadable(why: &str, spent: Spent) -> Carried {
    Carried::Failed(
        format!("the work's branch could not be read: {why}"),
        Failure::Other,
        program::Fields::default(),
        spent,
    )
}

/// What a round's end sees of the work's branch where it may not read it ([`branch::Looking::awaiting`]: another cell
/// that may change the work waits for the results of calls, and what the branch holds is that cell's to hand in): set
/// in `came.seen`, the blocks of the branch's data that the branch holds new and that an act of the engine's after the
/// cell reads, for a return that deals with what such an act wrote, since it is held to leaving one of them new. Nothing
/// of the branch is taken. What the return deals with is what the returns before it that it completes dealt with
/// (`carried`) and what it deals with itself, as the deciding code takes them together, so a return that commits after
/// one sent back, and names nothing again, is looked at for what the run dealt with. `answered_by` names the blocks the
/// act reads for those names. Done only for a round of a line that may change the work, whose return asks for no call
/// and deals with a block an act answers: every other round starts nothing more. The look is git's alone to make, so it
/// must start git, as the read of the head does: 3 starts for a plain commit on the head.
pub(crate) async fn see_what_a_held_read_leaves(
    place: &git::Place,
    looking: &branch::Looking,
    reads_only: bool,
    came: &mut Came,
    carried: &[BlockId],
    answered_by: impl FnOnce(&[BlockId]) -> Vec<BlockId>,
) -> Result<(), String> {
    if !looking.awaiting() || reads_only || !came.asks.is_empty() {
        return Ok(());
    }
    let mut named = carried.to_vec();
    // default: a return that does not say what it dealt with is an act of the engine's, never the return of an
    // agent's round, which `returns::came` always gives the names it deals with; so here it names nothing of its own,
    // and the names the run dealt with before it stand.
    for own in came.dealt_with.as_deref().unwrap_or_default() {
        if !named.contains(own) {
            named.push(own.clone());
        }
    }
    // Where no act answers what the run deals with, no block is named, and nothing is looked at.
    let reads = answered_by(&named);
    came.seen = looking.seen(place, &reads).await?;
    Ok(())
}

/// Where a round of a line that changes only the project's tests begins, kept with the work before its program is
/// started (`work::began_on::start`): the commit the work's branch is at, which the round is handed, read anew for each
/// round that has no entry. A round the records hold the entry of already, as one given again after the engine ended,
/// has it as it is kept, and so has a try the engine that ended left. A try with no entry, which a program begun before
/// entries were kept would leave, has nothing to be counted from, and is refused. Why where the branch could not be
/// read, the engine did not keep it, or there is none to keep.
async fn kept_start(
    place: &git::Place,
    (work, run, number): (&Work, RunId, usize),
    anew: bool,
    teller: &Teller,
) -> Result<Option<String>, String> {
    use work::began_on::{Start, start};
    let on = match (start(work, run, number), anew) {
        (Start::Kept(on), _) => return Ok(on),
        (Start::Read, true) => Some(head::tip(place).await?),
        (Start::Read, false) => {
            return Err("no record says which commit the round began on".to_string());
        }
    };
    if !teller.began_on(number, on.clone()).await {
        return Err("the engine did not keep it".to_string());
    }
    Ok(on)
}

/// What a round's end finds of the work in git once its return is read, added to what the round came back with
/// (`came`), after [`read_at_the_end`]: the work's change under the paths the project protects, the return saying why
/// the work changes each file (`given`); the names of the design tree's entries the
/// return's blocks give; the forms of the design tree's files; what a line of tests changed outside the tests, as the
/// step that takes it back found it (`outside`); the commits of the branch not on main that are not by
/// the installation's identity; and what the worktree holds uncommitted. `of` is the
/// round's cell in its flow, with the work as it is kept. `given` is what the return says why the work changes each file the
/// project protects, and each file of its expected values. Why where a look could not be
/// made, which fails the round.
pub(crate) async fn looks_at_the_end(
    of: &Frozen,
    place: &git::Place,
    (flow, cell, kept): (&flow::Compiled, &flow::CellSpec, &Work),
    came: &mut Came,
    (given, given_expected): (Reasons<'_>, Reasons<'_>),
    outside: Vec<Unmet>,
) -> Result<(), String> {
    // The look at the protected paths, where the line may change the work and the project protects a path, the look at
    // the project's expected values, and the look at the design tree's forms take the work's change from where the
    // branch left main, read once for all.
    let declared = of.declared();
    let paths = &declared.declaration.protected.paths;
    let expected_paths = declared.declaration.expected();
    let batch = flow.root == Some(flow::Root::Batch);
    if let Some(roles) = &flow.batch
        && came.asks.is_empty()
        && !came.stopped
        && !cell.reads_only
    {
        // Dialogue is a judgment of the checked assembly. Only Git knows whether
        // the mender committed something while answering the point.
        let tip = crate::head::tip(place).await?;
        let parts = driver::mq::parts(flow, kept)?.ok_or("Missing batch assembly")?;
        let mend = came.writes.iter_mut().find(|w| w.block == roles.action);
        let word = |w: &work::Handed| w.content.split_whitespace().next().map(str::to_owned);
        let done = mend.filter(|w| !driver::mq::again(&w.content));
        if let Some(write) = done {
            if word(write).as_deref() != Some(driver::mq::DONE) {
                came.found.push(Unmet::Unreadable {
                    why: format!(
                        "`{}` begins with {} or {}.",
                        roles.action,
                        driver::mq::DONE,
                        driver::mq::AGAIN
                    ),
                });
            }
            // A repair that no longer applies, or that waited for an answer, may be one that is not needed.
            if parts.tip == tip && parts.lost.is_empty() && !parts.asked {
                came.found.push(Unmet::Unreadable {
                    why: "Commit the mend first.".into(),
                });
            } else {
                let guarded = [paths.as_slice(), expected_paths].concat();
                let batch = driver::mq::open(flow, kept)?.ok_or("Missing batch")?;
                let wrong = match batch_branch::read(place, &parts, &tip, &batch.works).await? {
                    Err(why) => vec![why],
                    Ok(mended) => {
                        let asking = driver::mq::asking(kept, &cell.id, &came.said.questions);
                        let mut wrong: Vec<_> = mended.missing.filter(|_| !asking).into_iter().collect();
                        for m in &mended.merges {
                            let found = (m.before.as_str(), m.commit.as_str());
                            wrong.extend(batch_branch::forbidden_merge(place, found, &m.resolved, &guarded).await?);
                        }
                        // default: with no merge, the repairs begin at the tip handed out.
                        let from = mended.merges.last().map_or(&parts.tip, |m| &m.commit);
                        let mut resolved = parts.resolutions();
                        resolved.extend(mended.merges.iter().map(|m| &m.resolved));
                        let repaired = (from.as_str(), tip.as_str());
                        wrong.extend(batch_branch::forbidden_repair(place, repaired, &resolved, &guarded).await?);
                        wrong
                    }
                };
                came.found
                    .extend(wrong.into_iter().map(|why| Unmet::Unreadable { why }));
            }
            // The commit handed in, which the agent need not name.
            write.content = format!("{tip}\n{}", write.content);
        } else if parts.tip != tip {
            came.found.push(Unmet::Unreadable {
                why: format!(
                    "The branch changed. Hand in a mend that says `done` or restore {}.",
                    parts.tip
                ),
            });
        }
    }
    let protecting = !batch && !cell.reads_only && !paths.is_empty();
    let expecting = !batch && !cell.reads_only && !expected_paths.is_empty();
    let forming = !batch && !cell.reads_only && !cell.tests_only;
    let unreadable = |why: String| format!("the change under the protected paths could not be looked at: {why}");
    // What the worktree holds uncommitted is read once; a reason is for the content it was given with, committed or not.
    let left = match cell.reads_only {
        true => Vec::new(),
        false => uncommitted_in(place).await?,
    };
    let snapshot = match left.as_slice() {
        [Unmet::Uncommitted { .. }] if protecting || expecting => {
            let mut listed = paths.clone();
            listed.extend_from_slice(expected_paths);
            git::snapshot(&place.dir, &place.reference(), &listed)
                .await
                .map_err(unreadable)?
        }
        // default: a worktree with nothing uncommitted, or one in a merge, has no other content to keep a reason with.
        _ => None,
    };
    let base = match protecting || expecting || forming {
        true => {
            let identity = of.project().identity.get();
            let base = head::held(&place.dir, &of.main(), &place.reference(), &identity).await;
            Some(base.map_err(|why| if protecting { unreadable(why) } else { why })?)
        }
        false => None,
    };
    if !batch && !cell.reads_only {
        let words = &of.beside.asks.protected;
        let judging = declared.judging.clone();
        // The cell the answer to the question runs is the one the flow names for it, else the round's own. A return
        // that asks for calls is not sent back for a refused change left as it was: its run may yet change it.
        let answers_here =
            came.asks.is_empty() && flow.engine_asks_in.as_ref().is_none_or(|asks_in| *asks_in == cell.id);
        let temporary = declared.declaration.protected.temporary.as_slice();
        let of_paths = (paths.as_slice(), temporary, judging.as_ref());
        let texts = crate::sent_texts::Texts::of(&declared.declaration.protected, &of.beside.asks);
        let looked = protected::look(
            place,
            base.as_deref(),
            of_paths,
            protected::Asked::of(words, &texts),
            kept,
            (given, answers_here),
            snapshot.as_deref(),
        )
        .await;
        let looked = looked.map_err(unreadable)?;
        came.engine.extend(looked.asks.into_iter().chain(looked.asks_owner));
        came.protected_reasons = looked.reasons;
        let unexplained = looked.unexplained.into_iter().map(|path| Unmet::Unexplained { path });
        came.found.extend(unexplained);
        (came.found).extend(looked.refused.into_iter().map(|path| Unmet::Refused { path }));
    }
    if let (true, Some(base)) = (expecting, &base) {
        let at = (base.as_str(), expected_paths);
        look_at_the_expected(place, kept, came, given_expected, at, snapshot.as_deref()).await?;
    }
    // A return that writes a block whose lines name entries of the design tree is held to lines that each name an
    // entry the tree holds at the head of the work's branch, as the tree's format finds it.
    let naming: Vec<(BlockId, String)> = (came.writes.iter())
        .filter(|h| (flow.blocks.get(&h.block)).is_some_and(|b| b.names_tree_entries))
        .map(|h| (h.block.clone(), h.content.clone()))
        .collect();
    let (tree, head) = (
        declared.declaration.tree.as_str(),
        branch::read_at(place, branch::follows_main(flow)),
    );
    for (block, names) in &naming {
        let lines = crate::tree::unknown(&place.dir, tree, &of.beside.acts.tree.format, &head, names).await?;
        (came.found).extend(lines.into_iter().map(|line| Unmet::NotAnEntry {
            block: Some(block.clone()),
            line,
        }));
    }
    // Every return of a line that may change the work and not only its tests, one that asks for calls as well, leaves
    // the files of the design tree in their forms where the work's change against main changes the tree: its agent is
    // here to put them right, which a line of tests cannot, the tree being no test of the project's, and which no other
    // cell that runs while this one waits for its results is asked to.
    if let (true, Some(base)) = (forming, &base) {
        let lines = crate::tree::unformed(place, base, tree, &of.beside.acts.tree, &head).await?;
        if !lines.is_empty() {
            came.found.push(Unmet::TreeForm { lines });
        }
    }
    // Every return of a line that changes only the project's tests is sent back for what its round changed outside
    // them, one that asks for calls as well ([`outside_tests`]).
    came.found.extend(outside);
    // Every return of a line that may change the work is held to commits by the installation's identity, one that asks
    // for calls as well, since what it asks for may push them: each commit of the branch that main does not hold,
    // whoever made it and whenever (decision every-commit-is-by-the-installations-identity).
    if !cell.reads_only {
        let identity = of.project().identity.get();
        let found = git::not_by(&place.dir, &of.main(), &place.reference(), &identity).await?;
        (came.found).extend(found.into_iter().map(|commit| Unmet::NotByIdentity {
            commit: commit.commit,
            author: commit.author,
            committer: commit.committer,
            identity: identity.written(),
        }));
    }
    // Every return of a line that may change the work, one that asks for calls as well, leaves nothing uncommitted in
    // the worktree but what git ignores: its agent is here to put it right, which nothing later can, since nothing runs
    // a cell for the worktree, and another cell may run in it while this one waits for its results, which would be
    // held to what it left and could commit it as its own.
    came.found.extend(left);
    Ok(())
}

/// The look at the work's change under the project's expected values as a round of a line that may change the work
/// ends ([`expected`]), from `base`, where the branch left main, under these `paths`: the return
/// is sent back for each file of the change that nothing says why; the reasons, each with the change it was given for,
/// are kept with the return.
async fn look_at_the_expected(
    place: &git::Place,
    kept: &Work,
    came: &mut Came,
    given: &BTreeMap<String, String>,
    (base, paths): (&str, &[String]),
    snapshot: Option<&str>,
) -> Result<(), String> {
    let unreadable =
        |why: String| format!("the change under the project's expected values could not be looked at: {why}");
    let looked = (expected::look(place, base, paths, kept, given, snapshot).await).map_err(unreadable)?;
    let unexplained = looked
        .unexplained
        .into_iter()
        .map(|path| Unmet::UnexplainedExpected { path });
    came.found.extend(unexplained);
    came.expected = looked.explained;
    Ok(())
}

/// What the worktree holds uncommitted as a round of a line that may change the work ends: a merge begun and not
/// committed, with what git says of it, or else the files git tracks that are changed and not committed and the files
/// it neither tracks nor ignores, which another cell's commit of everything would take.
pub(crate) async fn uncommitted_in(place: &git::Place) -> Result<Vec<Unmet>, String> {
    let dir = git::worktree(place)?;
    let changes = git::left_in(&dir).await?;
    if git::merging(&dir).await? {
        return Ok(vec![Unmet::Merging { changes }]);
    }
    if changes.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![Unmet::Uncommitted { changes }])
}

/// Takes away the checkout at the place a fork of the work ran in and the work's temporary directory, holding the
/// repository, saying where it cannot; one already gone is passed, and where a start of the reopened work has since
/// checked the work's branch out there, that is the work's worktree, and it and the directory stay. The repository is held so that no start attaches it between the look and the removal.
async fn removed(
    project: &Project,
    repository: &tokio::sync::Mutex<()>,
    place: &git::Place,
    temp: &Path,
    work: WorkNumber,
) {
    let _held = repository.lock().await;
    let attached = git::said(Git::Read, &place.dir, &["symbolic-ref", "--quiet", "HEAD"]).await;
    // default: a checkout that cannot be asked, as one that is gone, is not on a branch.
    if attached.is_ok_and(|said| said.ok) {
        return;
    }
    if let Err(why) = git::remove(project, place).await {
        engine_log::say!("The checkout {work} was forked in could not be taken away: {why}");
    }
    if let Err(why) = tools::remove_work_dir(temp).await {
        engine_log::say!("The temporary directory of {work} could not be removed: {why}");
    }
}

/// Where a cost of the work's that is not known is looked for from: the place where it was last let on
/// after the engine paused it, or its start.
fn stretch(work: &Work) -> decide::Seq {
    let pauses = &work.records.pauses;
    (pauses.iter().enumerate())
        .filter(|(i, p)| {
            !p.paused
                && pauses[..*i]
                    .iter()
                    .rev()
                    .find(|q| q.paused)
                    .is_some_and(|q| q.by == Pauser::Engine && q.batch.is_none())
        })
        .map(|(_, p)| p.at)
        .max()
        // default: a work never let on after an engine pause counts from its start, as the doc says.
        .unwrap_or(decide::Seq(0))
}

/// When the account's usage limit resets, where the failure is that limit and the program's stream or its report says
/// when, the time now read by the clock.
fn resets(
    failure: Failure,
    report: &str,
    said: &program::Fields,
    clock: &dyn Clock,
    program: &dyn Program,
) -> Option<work::Time> {
    if failure != Failure::UsageLimit {
        return None;
    }
    // default: the usage limit's reset time is an Option that already means not known, so a clock that cannot be read
    // gives no time while the failure is still the usage limit.
    let now = clock.now().ok()?;
    failure::resets(report, said, now.0, &crate::outside::zone_offset, program).map(work::Time)
}

/// A round that failed, with the reason in the engine's words, `why`, and what the program itself reported of it,
/// `report`: the kind of the failure, and where that is the usage limit when it resets, are told by the report and by
/// what the program's stream said in its fields, and by none of the engine's words. The time is kept in what the stream
/// said (`resets`), as the failure's own.
fn failed_round(
    why: String,
    report: &str,
    mut said: program::Fields,
    spent: Option<Spent>,
    clock: &dyn Clock,
    program: &dyn Program,
) -> Carried {
    let kind = failure::of(report, &said, spent.as_ref(), program);
    if kind == Failure::UsageLimit {
        said.resets = resets(kind, report, &said, clock, program).map(|time| time.0);
    }
    // default: `None` arrives only where the stream made no call and every line was read, and a stream with a line that
    // cannot be read gives `Some` of a spend not known.
    Carried::Failed(why, kind, said, spent.unwrap_or(Spent::NOTHING))
}

/// How many compactions of the session the file of marks holds, a byte for each: none where there is no file, and why
/// where it cannot be read.
async fn marked(marks: &Path) -> Result<u32, String> {
    match tokio::fs::metadata(marks).await {
        // default: a marks file whose length does not fit a u32 clamps at the largest u32.
        Ok(marks) => Ok(u32::try_from(marks.len()).unwrap_or(u32::MAX)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(e) => Err(format!("{}: {e}", marks.display())),
    }
}

/// Takes a file a hook appends to, the marks of a try's compactions or its calls, away before the try, so that it counts
/// its own alone: why, where a file that is there cannot be taken away, since an earlier try's would then be counted as
/// this try's.
async fn cleared(appended: &Path) -> Result<(), String> {
    match tokio::fs::remove_file(appended).await {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{} cannot be taken away: {e}", appended.display())),
    }
}

/// The number of the next try of the round, and where it keeps what it is told and its stream: the first that has
/// kept nothing yet; why, where it cannot be told whether a try kept something, since a number given to a try that
/// kept something would write over it.
async fn attempt(base: &Path) -> Result<(usize, PathBuf, PathBuf), String> {
    let mut n = 1;
    loop {
        let at = kept::at(base, n).0;
        match tokio::fs::try_exists(&at).await {
            Ok(true) => n += 1,
            Ok(false) => return Ok((n, at, kept::stream_at(base, n))),
            Err(e) => return Err(format!("{}: {e}", at.display())),
        }
    }
}

/// What a try runs on and what its message fills into its session, as it keeps them beside its message before its
/// program is begun ([`kept::entered_at`]).
#[derive(Serialize, Deserialize)]
struct Entered {
    on: RanOn,
    fills: Vec<Fill>,
}

/// Keeps what the try runs on and fills at `at`, whole or not at all, so that a stop in the middle leaves no file a
/// try's reading takes for what it entered.
async fn keep_entered(at: &Path, entered: &Entered) -> Result<(), String> {
    let kept = serde_json::to_vec(entered).map_err(|e| format!("{}: {e}", at.display()))?;
    let writing = at.with_extension("json.part");
    write(&writing, &kept).await?;
    tokio::fs::rename(&writing, at)
        .await
        .map_err(|e| format!("{}: {e}", at.display()))
}

/// What the try whose file this is kept of what it ran on and filled; none where it kept none, as a try kept before
/// tries kept it. A file kept before tries kept their program ran on the program that ran every try then, `earlier`. A
/// file that cannot be read, or is not what a try entered, is the error: it is not a try that kept none.
async fn entered_of(at: &Path, earlier: &str) -> Result<Option<Entered>, String> {
    let bytes = match tokio::fs::read(at).await {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{} cannot be read: {e}", at.display())),
    };
    let not_entered = |e: serde_json::Error| format!("{} is not what a try entered: {e}", at.display());
    let mut kept: serde_json::Value = serde_json::from_slice(&bytes).map_err(not_entered)?;
    if let Some(on) = kept.get_mut("on").and_then(|on| on.as_object_mut()) {
        on.entry("program").or_insert_with(|| earlier.into());
    }
    serde_json::from_value(kept).map(Some).map_err(not_entered)
}

/// Keeps what the try of this number of the round is told, at `at`: where an earlier try of the round was told the
/// same, as a second name of the file that try keeps it in, so that a message given again is stored once and found
/// as every try's is; otherwise, and where the file system cannot give a file a second name, in a file of its own.
async fn keep_told(base: &Path, n: usize, at: &Path, told: &str) -> Result<(), String> {
    for k in (1..n).rev() {
        let earlier = kept::at(base, k).0;
        let same = match tokio::fs::metadata(&earlier).await {
            Ok(meta) if meta.len() == told.len() as u64 => {
                (tokio::fs::read(&earlier).await).is_ok_and(|kept| kept == told.as_bytes())
            }
            // default: an earlier try's file that cannot be read or differs just means no second name is made and the
            // message is written whole, and a failed hard link is said on stderr.
            _ => false,
        };
        if !same {
            continue;
        }
        match tokio::fs::hard_link(&earlier, at).await {
            Ok(()) => return Ok(()),
            Err(e) => {
                engine_log::say!(
                    "{} is kept whole, as it could not be a second name of {}: {e}",
                    at.display(),
                    earlier.display()
                );
                break;
            }
        }
    }
    write(at, told.as_bytes()).await
}

/// The stream of a try as it comes: read, and each line kept that is kept with the round ([`cli::Stream::line`]),
/// written to its file as it comes; the first fault of the writing is kept, and said once the try has ended.
struct Keeping {
    stream: cli::Stream,
    file: std::fs::File,
    path: PathBuf,
    fault: Option<std::io::Error>,
    /// The file a hook of the program appends a line to for each call, read as the program's own lines come.
    calls: Option<Tail>,
}

/// What a fork's program printed, line by line in the order its stream took them, the hook's lines for the calls
/// among them, kept in memory and in the file the fork keeps its stream in.
struct Lines {
    /// Every line taken, each with its newline.
    bytes: Vec<u8>,
    file: std::fs::File,
}

impl Lines {
    /// No line yet, each line to be kept in the file at this path too as it is taken.
    fn of(path: &Path) -> Result<Lines, KeptFailed> {
        let file = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .map_err(|e| KeptFailed::of(path, &e))?;
        Ok(Lines {
            bytes: Vec::new(),
            file,
        })
    }

    /// Takes the line, whole, in memory and in the file, so that a fork the engine ends on has its stream as far as it
    /// came.
    fn push(&mut self, line: &[u8]) {
        // default: an ordinary fork writes its in-memory stream whole as it ends.
        let _ = self.push_kept(line);
    }

    fn push_kept(&mut self, line: &[u8]) -> std::io::Result<()> {
        use std::io::Write;
        let before = self.bytes.len();
        self.bytes.extend_from_slice(line);
        self.bytes.push(b'\n');
        self.file.write_all(&self.bytes[before..])
    }
}

/// A file another process appends lines to, read from where it was last read: each line once it is whole.
struct Tail {
    path: PathBuf,
    /// How much of the file was read.
    at: u64,
    /// What was read after the last whole line.
    part: Vec<u8>,
}

impl Tail {
    /// The file at this path, read from its start.
    fn of(path: &Path) -> Tail {
        Tail {
            path: path.to_path_buf(),
            at: 0,
            part: Vec::new(),
        }
    }

    /// The lines appended whole since it was last read, each without its newline; none where the file is not there,
    /// as before its first line.
    fn lines(&mut self) -> std::io::Result<Vec<Vec<u8>>> {
        use std::io::{Read, Seek, SeekFrom};
        let mut file = match std::fs::File::open(&self.path) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        file.seek(SeekFrom::Start(self.at))?;
        let read = file.read_to_end(&mut self.part)?;
        self.at += read as u64;
        let Some(end) = self.part.iter().rposition(|b| *b == b'\n') else {
            return Ok(Vec::new());
        };
        let rest = self.part.split_off(end + 1);
        let whole = std::mem::replace(&mut self.part, rest);
        Ok((whole.split(|b| *b == b'\n'))
            .filter(|line| !line.is_empty())
            .map(<[u8]>::to_vec)
            .collect())
    }
}

impl Keeping {
    /// Keeping a stream of the program in the file, which is made anew, with the lines a hook appends to `calls` for
    /// each call, where it is given, taken into the stream in the order they come.
    fn to(path: &Path, program: &Arc<dyn Program>, calls: Option<&Path>) -> Result<Keeping, String> {
        let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Keeping {
            stream: cli::Stream::of(program),
            file,
            path: path.to_path_buf(),
            fault: None,
            calls: calls.map(Tail::of),
        })
    }

    /// Takes into the stream the lines the hook appended for calls since they were last taken, in their order, and
    /// says whether any is kept. The hook appends a call's line before the program goes on and prints what follows
    /// the call, so taken before each of the program's own lines, a call is kept before every line printed after it;
    /// a line printed just before a call may be read after it.
    fn calls_in(&mut self) -> bool {
        let Some(tail) = self.calls.as_mut() else {
            return false;
        };
        let lines = match tail.lines() {
            Ok(lines) => lines,
            Err(e) => {
                let path = tail.path.display().to_string();
                self.fault
                    .get_or_insert(std::io::Error::new(e.kind(), format!("{path}: {e}")));
                return false;
            }
        };
        let mut kept = false;
        for line in lines {
            kept |= self.take(&line);
        }
        kept
    }

    /// The calls of the session's own agent the stream has told so far.
    fn calls(&self) -> &cli::Calls {
        &self.stream.own
    }

    /// What the try's calls came to ([`measures`]).
    fn measures(&self, given: u64, before: BTreeMap<String, String>, priced: bool) -> Option<Measures> {
        measures(&self.stream, given, before, priced)
    }

    /// Takes a line of the program's output, without its newline, after the lines the hook appended for calls before
    /// it, and says whether any is kept with the round: a line that is not changes nothing of what the stream holds,
    /// calls and cost included.
    fn line_with_usage(&mut self, line: &[u8], observe: impl FnMut(&driver::Said)) -> bool {
        let calls = self.calls_in();
        self.take_with_usage(line, observe) || calls
    }

    /// Takes a line of the stream, without its newline, keeping it where the program's reader says it is kept.
    fn take(&mut self, line: &[u8]) -> bool {
        self.take_with_usage(line, |_| {})
    }

    fn take_with_usage(&mut self, line: &[u8], observe: impl FnMut(&driver::Said)) -> bool {
        use std::io::Write;
        let kept = self.stream.line_with_usage(line, observe);
        if kept && self.fault.is_none() {
            let written = (self.file.write_all(line)).and_then(|()| self.file.write_all(b"\n"));
            self.fault = written.err();
        }
        kept
    }

    /// The stream as it was read, with the lines the hook appended for calls after the program's last line; or why it
    /// could not be kept.
    fn done(mut self) -> Result<cli::Stream, String> {
        self.calls_in();
        match self.fault {
            Some(e) => Err(format!("{}: {e}", self.path.display())),
            None => Ok(self.stream),
        }
    }
}

/// What a try's calls came to, as its stream told them, given a message of this many characters, with what came before
/// the session's messages and the program's version, tools and agents as its stream told them, and whether what it took
/// is priced from its calls; none where its program printed nothing.
fn measures(stream: &cli::Stream, given: u64, mut before: BTreeMap<String, String>, priced: bool) -> Option<Measures> {
    if stream.is_empty() {
        return None;
    }
    let begun = stream.begun();
    if let Some(version) = begun.and_then(|begun| begun.version.as_ref()) {
        before.insert("program".to_string(), version.clone());
    }
    // What the program says it gave the model, which it may change with the engine's arguments the same: the cache
    // reads the tools before anything else in the prompt, in the order given.
    for (part, names) in [
        ("program_tools", begun.and_then(|begun| begun.tools.as_ref())),
        ("program_agents", begun.and_then(|begun| begun.agents.as_ref())),
    ] {
        if let Some(names) = names {
            before.insert(part.to_string(), work::digest(&names.join("\n")));
        }
    }
    let calls = &stream.own;
    // The program's own count where it printed its result; what the stream told of the agent's calls where not, as of
    // a try that was stopped.
    let (fresh, read, written, thinking, turns) =
        // default: where the program printed no result the counts come from the calls its stream told, as the comment
        // says.
        (stream.printed()).unwrap_or((calls.fresh, calls.read, calls.written, None, u64::from(calls.count)));
    Some(Measures {
        input_tokens: fresh,
        cache_read_tokens: read,
        cache_written_tokens: written,
        thinking_tokens: thinking,
        turns,
        model_calls: calls.count,
        first_read: calls.first.map(|(read, _)| read),
        first_context: calls.first.map(|(_, whole)| whole),
        added: calls.added,
        compacted_first: calls.compacted_first,
        given,
        before,
        received: stream.began(),
        // Only the run guard, which stops no round now, found a try past its lines.
        crossed: false,
        priced,
    })
}

/// How a round's program is begun: going on from the try a process of the engine that ended left, or anew, given the
/// credential of the account the round was handed out with.
enum Begun {
    Left(Box<Left>),
    Anew(Credential, RanOn),
}

impl Begun {
    /// The try left, where the round goes on from one.
    fn left(self) -> Option<Left> {
        match self {
            Begun::Left(left) => Some(*left),
            Begun::Anew(..) => None,
        }
    }
}

/// What is done with main as a round of the cell begins anew, before its program starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WithMain {
    /// The work follows main: its directory is moved to the head of main the run is to see, with no merge
    /// ([`follows`]).
    Follows,
    /// The run's first round takes main into the work's branch by a merge, or only tries it ([`catch_up`]).
    TakesIn,
    /// Nothing: the round works on the work as it stands.
    Nothing,
}

impl WithMain {
    /// As the cell says: a cell on a line that follows main follows it and never takes it in by a merge, whatever its
    /// own key says; any other cell that takes main in takes it in.
    fn of(cell: &flow::CellSpec) -> WithMain {
        match (cell.follows_main, cell.takes_main) {
            (true, _) => WithMain::Follows,
            (false, true) => WithMain::TakesIn,
            (false, false) => WithMain::Nothing,
        }
    }
}

/// A try of a round that the process of the engine that gave it left as it ended ([`Inner::left`]).
struct Left {
    /// Its program's stream, read from what the try kept of it.
    stream: cli::Stream,
    /// How many times the program compacted the session during it.
    compactions: u32,
}

/// The account whose usage the loop is to read by the program's own start now that a call was made under it: the account
/// the start runs under, where the program says nothing of the usage in its stream and has a start of its own that
/// reads it ([`program::Program::usage_start`]); none otherwise.
fn usage_due(program: &dyn Program, account: Option<&str>) -> Option<String> {
    program.usage_start()?;
    account.map(str::to_string)
}

/// How many calls of a start's stream the loop has been told of, so that it is told once for each call that comes and
/// for none again: a try of a round and a fork each have one for their start.
#[derive(Default)]
struct UsageAsks {
    calls: usize,
}

impl UsageAsks {
    /// The account whose usage is due now ([`usage_due`]), where the stream holds more calls than it did when this
    /// was last asked, the calls of a subagent among them: they are made under the same account, and take its usage.
    /// None where no call came since, as at the end of a start whose last line the stream took before its last call.
    fn due(&mut self, stream: &cli::Stream, program: &dyn Program, account: Option<&str>) -> Option<String> {
        let calls = stream.calls_made();
        if calls <= self.calls {
            return None;
        }
        self.calls = calls;
        usage_due(program, account)
    }
}

/// Says to the loop what came of the try of this number: each of these compactions of the session during it as the
/// session reopened, while the round is still under way, and what its calls came to, where they are said.
fn tell_try(teller: &Teller, line: &str, n: usize, compactions: u32, measures: Option<Measures>) {
    for _ in 0..compactions {
        teller.session_began(line.to_string(), Why::Compacted);
    }
    if let Some(measures) = measures {
        teller.measured(n, measures);
    }
}

/// Why a try whose stream said it would not end by itself failed, in the words beside the flows with what the line
/// that said so said, of the kind of cause it said; and what it took: its calls at their models' prices, with its
/// compactions.
fn stopped_by_its_stream(
    (kind, said): &(Failure, String),
    words: &flow::agents::ProgramWords,
    stream: &cli::Stream,
    compactions: u32,
) -> Carried {
    let why = flow::agents::fill(&words.stopped, &[("said", said.as_str())]);
    let spent = Spent {
        compactions,
        ..stream.spent()
    };
    Carried::Failed(why, *kind, program::Fields::default(), spent)
}

/// The directory the files of a start of the program are written in, which no other start uses: beside the round,
/// as its base names it, by what the start is of (a try's number, a ping).
fn own_files(base: &Path, of: &str) -> PathBuf {
    base.with_extension(format!("{of}.files"))
}

/// Writes each file a start of the program names, before the program is started, making its directory where there
/// is none.
async fn write_files(files: &[(PathBuf, Vec<u8>)]) -> Result<(), String> {
    write_files_kept(files).await.map_err(|lost| lost.why)
}

async fn write_files_kept(files: &[(PathBuf, Vec<u8>)]) -> Result<(), KeptFailed> {
    for (path, bytes) in files {
        write_kept(path, bytes).await?;
    }
    Ok(())
}

/// What a try the process of the engine that gave it left took, as what it kept of its stream says: what its result
/// says, where it printed one, or else its calls at their models' prices; with its compactions.
fn spent_of(left: Left) -> Spent {
    let spent = left.stream.what_it_took();
    Spent {
        compactions: left.compactions,
        ..spent
    }
}

/// A round that fails, for this reason, before its program could be run: as any such round, where it has no try a
/// process of the engine that ended left; else as a failure of the kind any such round's is, having taken what that
/// try took, which is the round's.
fn failed_before(left: Option<Left>, why: String) -> Result<Carried, String> {
    match left {
        None => Err(why),
        Some(left) => Ok(Carried::Failed(
            why,
            Failure::Other,
            program::Fields::default(),
            spent_of(left),
        )),
    }
}

/// What a return of a round that changes only the project's tests is sent back for: each file the round changed outside
/// them, which the engine took back or is to, as the restores the records hold of the round and the one just made name
/// them, each with the commit that holds the round's version of it.
fn outside_tests(
    work: &Work,
    (run, round): (RunId, usize),
    restored: Option<&Result<Option<restoring::Made>, restoring::Unmade>>,
) -> Vec<Unmet> {
    use work::restores::{Outcome, outcome};
    let mut files = BTreeMap::new();
    for restore in work::restores::standing(work).filter(|r| r.run == run && r.round == round) {
        if matches!(outcome(work, restore.at), Some(Outcome::Settled | Outcome::Nothing)) {
            continue;
        }
        for file in &restore.files {
            files.insert(file.path.clone(), restore.agents.clone());
        }
    }
    match restored {
        Some(Ok(Some(made))) => {
            for path in &made.files {
                files.insert(path.clone(), Some(made.agents.clone()));
            }
        }
        Some(Err(unmade)) => {
            for path in &unmade.files {
                files.insert(path.clone(), unmade.agents.clone());
            }
        }
        // default: a round with nothing to take back adds no file.
        _ => {}
    }
    (files.into_iter())
        .map(|(path, agents)| Unmet::NotATest {
            path,
            from: None,
            agents,
        })
        .collect()
}

/// What a round of the line is told of the files the engine took back after an earlier round of the line that had no
/// return of its own, as one that failed or was stopped, until a later round of the line returns, and of what was
/// `settled` as this round began with a commit no send-back names: `fault`, the words a return is sent back with, for
/// each file.
fn taken_back(
    flow: &flow::Compiled,
    work: &Work,
    line: &str,
    fault: &str,
    settled: &[restoring::CameOf],
) -> Vec<String> {
    use work::restores::{Outcome, outcome};
    let on_line = |run: RunId| {
        let started = work.records.started.iter().find(|s| s.run == run);
        let cell = started.and_then(|s| flow.cells.iter().find(|c| c.id == s.cell));
        cell.is_some_and(|c| c.line.as_deref() == Some(line))
    };
    let returned = |run: RunId, round: usize| {
        !work.records.run_abandoned(run)
            && matches!(work.back.get(&(run, round)).map(|b| &**b), Some(Back::Returned { .. }))
    };
    let mut files = BTreeMap::new();
    for restore in work::restores::standing(work) {
        let now = (settled.iter()).find(|s| s.run == restore.run && s.round == restore.round);
        let (agents, paths): (Option<&String>, Vec<&String>) = match now.map(|s| &s.made) {
            // Settled with nothing taken back.
            Some(None) => continue,
            Some(Some(made)) => (Some(&made.agents), made.files.iter().collect()),
            None => (restore.agents.as_ref(), restore.files.iter().map(|f| &f.path).collect()),
        };
        // A commit the records did not name is one nobody has been told of.
        let told = agents == restore.agents.as_ref()
            && (returned(restore.run, restore.round)
                || matches!(outcome(work, restore.at), Some(Outcome::Settled | Outcome::Nothing))
                || work.back.in_order().any(|(&(run, round), _)| {
                    on_line(run)
                        && returned(run, round)
                        && work::sessions::began_at(work, run, round).is_some_and(|at| at > restore.at)
                }));
        if told || !on_line(restore.run) {
            continue;
        }
        if let Some(agents) = agents {
            for path in paths {
                files.insert(path.clone(), agents.clone());
            }
        }
    }
    (files.iter())
        .map(|(path, agents)| flow::agents::fill(fault, &[("path", path), ("agents", agents)]))
        .collect()
}

/// Whether a try of the round found its line's session lost, and began it again under its id: as the records say, once
/// for the round.
fn lost_in(work: &Work, line: &str, round: &Round) -> bool {
    let began = work::sessions::began_at(work, round.run, round.number);
    (work::sessions::of_line(work, line)).any(|s| s.why == Why::Lost && began.is_some_and(|at| at < s.at))
}

/// Of a round given again after the process of the engine that gave it ended while a try of it ran: that try's number
/// and its program's stream, read from what the try kept of it by the program it ran with, of those registered
/// ([`kept::program_of_try`]), where the program said it began, reached the service or printed its result. None where
/// the round has kept no try, or its last try's program said none of these, as one the engine ended before it read its
/// message, or one the program refused to begin or to go on in, on its standard error or in a result that is all its
/// stream holds, which is given again. Why not, where a stream is kept and no program of those registered reads it, or
/// where the stream or the round's calls file cannot be read. The stream takes in, after what it kept, each whole line a
/// hook of the program appended for a call that the try did not keep, as one appended after the engine read the
/// program's last line or after it ended, and keeps it too.
async fn left_try(base: &Path, programs: &Registry) -> Result<Option<(usize, cli::Stream)>, kept::NoProgram> {
    let (next, ..) = attempt(base)
        .await
        .map_err(|why| kept::NoProgram::Unreadable(base.to_path_buf(), why))?;
    let Some(last) = next.checked_sub(1).filter(|n| *n > 0) else {
        return Ok(None);
    };
    let at = kept::stream_at(base, last);
    let printed = match tokio::fs::read(&at).await {
        Ok(printed) => printed,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(kept::NoProgram::Unreadable(at, e.to_string())),
    };
    let program = kept::program_of_try(base, last, programs)?;
    let mut stream = cli::Stream::of(&program);
    let lines = || printed.split(|b| *b == b'\n');
    for line in lines() {
        stream.line(line);
    }
    // The round's calls file holds its last try's calls alone, each line of its own, as the hook appends each call's
    // line in one write: a line the stream kept is one the try took in already.
    // A calls file that cannot be read is said, as a stream that cannot be read is: the calls it holds would go
    // uncounted.
    let calls_at = base.with_extension("calls");
    let calls = Tail::of(&calls_at)
        .lines()
        .map_err(|e| kept::NoProgram::Unreadable(calls_at.clone(), e.to_string()))?;
    let kept_lines: std::collections::BTreeSet<&[u8]> = lines().collect();
    let mut late = Vec::new();
    for call in calls {
        if !kept_lines.contains(call.as_slice()) && stream.line(&call) {
            late.extend_from_slice(&call);
            late.push(b'\n');
        }
    }
    if !late.is_empty() {
        if !printed.ends_with(b"\n") {
            late.insert(0, b'\n');
        }
        if let Err(e) = append(&at, &late).await {
            engine_log::say!(
                "{}: the calls the try did not keep could not be kept: {e}",
                at.display()
            );
        }
    }
    let said = stream.began() || stream.took().is_some() || stream.has_result();
    Ok((said && stream.refusal().is_none()).then_some((last, stream)))
}

/// Appends these bytes to the file at this path, which is there.
async fn append(at: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use tokio::io::AsyncWriteExt;
    let mut file = tokio::fs::OpenOptions::new().append(true).open(at).await?;
    file.write_all(bytes).await?;
    file.flush().await
}

/// The last message of the round of this base in its session, as its tries' streams name it, read by the session's
/// program ([`Program::last_message`]): the latest try's that names one, since a try that ended naming none, as one
/// that found its session lost or in use, left the session as the try before it did. None where no try's stream names
/// one; why, where one cannot be read.
async fn last_message_of(base: &Path, program: &dyn Program) -> Result<Option<String>, String> {
    let (next, ..) = attempt(base).await?;
    for n in (1..next).rev() {
        let at = kept::stream_at(base, n);
        match tokio::fs::read(&at).await {
            Ok(stream) => {
                // default: `file_name().unwrap_or_default()` only shapes a name inside the error saying the stream
                // cannot be read, and any other read error is returned.
                let name = at.file_name().unwrap_or_default().to_string_lossy().to_string();
                if let Some(id) = program
                    .last_message(&stream)
                    .map_err(|why| format!("The round's stream {name}: {why}"))?
                {
                    return Ok(Some(id));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                // default: `file_name().unwrap_or_default()` only shapes a name inside the error saying the stream
                // cannot be read, and any other read error is returned.
                let name = at.file_name().unwrap_or_default().to_string_lossy().to_string();
                return Err(format!("The round's stream {name} cannot be read: {e}."));
            }
        }
    }
    Ok(None)
}

/// Where what the owner says to the round of this base waits for its hook, and where the hook moves what it gave: the
/// one place the round's command line is given and the telling puts the words.
fn words(base: &Path) -> Words {
    Words {
        waiting: base.with_extension("words.json"),
        given: base.with_extension("given"),
    }
}

/// What a round under way is told, as the message's file words it: of a message to its line, in the words of `said`,
/// the message as the line is given it, which says what to do with it; or, for a round told to hand in what it has for
/// the owner turning to a cell before its own, in the words of `hurried`, which name who wrote the version (`by`).
fn said(beside: &Beside, told: &Telling, by: &str) -> String {
    let message = &beside.message;
    let number = told.number.to_string();
    let places = [
        ("entry", told.entry.as_str()),
        ("block", told.block.as_str()),
        ("number", number.as_str()),
        ("by", by),
    ];
    let text = if told.hurry { &message.hurried } else { &message.said };
    flow::agents::fill(text, &places)
}

/// Writes the file, making its directory where there is none.
async fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    write_kept(path, bytes).await.map_err(|lost| lost.why)
}

/// Why a file the engine keeps for a fork could not be written or read: what the failure says, with the path, for the
/// command line and the engine's log, and the kind of it, which holds no path, for the tool's reply.
struct KeptFailed {
    why: String,
    kind: std::io::ErrorKind,
}

impl KeptFailed {
    fn of(path: &Path, error: &std::io::Error) -> Self {
        KeptFailed {
            why: format!("{}: {error}", path.display()),
            kind: error.kind(),
        }
    }

    /// The end of a fork whose program ran, that could not keep or read this file of it.
    fn ends(&self, file: ForkFile) -> ForkEnd {
        ForkEnd::OutputIo(ForkIo { file, kind: self.kind })
    }

    /// The fork refused before its program started, as this file of it could not be written.
    fn before_start(file: ForkFile) -> impl FnOnce(KeptFailed) -> ForkFailed {
        move |lost| {
            let io = ForkIo { file, kind: lost.kind };
            ForkFailed::before_start(lost.why, ForkPreparation::OwnFilesUnwritable(io))
        }
    }
}

/// Writes a file, its directory made first: a failure of either is the file's.
async fn write_kept(path: &Path, bytes: &[u8]) -> Result<(), KeptFailed> {
    if let Some(dir) = path.parent() {
        tokio::fs::create_dir_all(dir)
            .await
            .map_err(|e| KeptFailed::of(dir, &e))?;
    }
    tokio::fs::write(path, bytes)
        .await
        .map_err(|e| KeptFailed::of(path, &e))
}

/// The blocks of a form of return, as the program is given it (`flow::form`), that hold a text: those of the outcome's
/// outputs whose shape is a string with no values to choose among. A form that cannot be read has none.
fn text_blocks(form: &str) -> Vec<String> {
    // default: a form that cannot be read holds no text block, so each block asked for is refused, naming none.
    let Ok(form) = serde_json::from_str::<serde_json::Value>(form) else {
        return Vec::new();
    };
    let outputs = form.pointer("/properties/outcome/properties/outputs/properties");
    let Some(serde_json::Value::Object(blocks)) = outputs else {
        return Vec::new();
    };
    (blocks.iter())
        .filter(|(_, shape)| {
            shape.get("type").and_then(|t| t.as_str()) == Some("string") && shape.get("enum").is_none()
        })
        .map(|(name, _)| name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use decide::{Pause, Returned, Round as Began, Seq};
    use service::{ForkAttempt, Token};
    use store::AccountAct;

    use super::*;

    /// The programs the engine's binary registers: Claude's command line.
    fn programs() -> Registry {
        Registry::new(vec![Arc::new(claude::Claude)], "claude").expect("one program")
    }

    // A read of the settings inside a round takes the settings the round began with, whatever is put in force while it
    // runs, and a read outside a round takes those in force now. Fails where a round's later read sees settings put in
    // force after it began.
    #[tokio::test]
    async fn a_round_reads_the_settings_it_began_with_while_others_are_put_in_force() {
        let dir = tempfile::tempdir().expect("a directory");
        let settings = Settings::read(include_str!("../install.sample.toml"), &programs()).expect("the sample reads");
        let agents = Agents::with_clock(
            settings.clone(),
            Programs::new(programs()),
            dir.path().to_path_buf(),
            Uuid::nil(),
            BTreeMap::new(),
            Arc::new(service::KeptTokens::new()),
            Arc::new(SystemClock),
        );
        let before = settings.items.title_max;
        // The work is made as a round is given, and run after others are put in force, as a spawned task is.
        let round = within_the_settings_in_force_now(agents.inner.settings.clone(), async {
            assert_eq!(agents.inner.settings_now().items.title_max, before, "inside the round");
        });
        let mut later = settings.clone();
        later.items.title_max = before + 1;
        agents.put_in_force(later, BTreeMap::new(), &BTreeSet::new());
        round.await;
        assert_eq!(agents.inner.settings_now().items.title_max, before + 1, "outside it");
    }

    // What a round's calls cost is worked out at the prices of the settings the round was given, whatever prices are put
    // in force while it runs, and what is priced outside a round, as a fork's calls are, at those in force now. Fails
    // where a price is read from the settings in force when it is read, which prices a round by settings it did not run
    // on. Microseconds.
    #[tokio::test]
    async fn a_round_is_priced_at_the_prices_of_the_settings_it_was_given_and_not_those_put_in_force_after() {
        let dir = tempfile::tempdir().expect("a directory");
        let priced_at = |input: f64| {
            let mut settings =
                Settings::read(include_str!("../install.sample.toml"), &programs()).expect("the sample reads");
            let prices = crate::settings::ModelPrices {
                input,
                cached: 0.125,
                output: 10.0,
            };
            let mut table = settings.program_named("claude").expect("claude's table").clone();
            table.prices = [("claude-sonnet-5-5".to_string(), prices)].into();
            settings.agents.programs.insert("codex".to_string(), table);
            (settings, prices.prices())
        };
        let (first, at_first) = priced_at(1.25);
        let (second, at_second) = priced_at(2.5);
        assert_ne!(at_first, at_second);
        let agents = Agents::with_clock(
            first,
            Programs::new(programs()),
            dir.path().to_path_buf(),
            Uuid::nil(),
            BTreeMap::new(),
            Arc::new(service::KeptTokens::new()),
            Arc::new(SystemClock),
        );
        let model = ("codex".to_string(), "claude-sonnet-5-5".to_string());
        // The work is made as a round is given, and run after others are put in force, as a spawned task is.
        let round = within_the_settings_in_force_now(agents.inner.settings.clone(), async {
            agents.inner.given_prices(&codex::Codex)
        });
        agents.put_in_force(second, BTreeMap::new(), &BTreeSet::new());
        let inside = round.await.expect("it reports no cost");
        assert_eq!(inside.get(&model), Some(&at_first), "inside the round");
        let outside = agents.inner.given_prices(&codex::Codex).expect("it reports no cost");
        assert_eq!(outside.get(&model), Some(&at_second), "outside it");
    }

    fn pause(at: u64, paused: bool, by: Pauser) -> Pause {
        Pause {
            paused,
            at: Seq(at),
            by,
            why: None,
            waits_for: Vec::new(),
            batch: None,
            waits_on_owner: false,
        }
    }

    /// A pause or a letting on written in the first batch of pauses of every work going on.
    fn batched(at: u64, paused: bool, by: Pauser) -> Pause {
        Pause {
            batch: Some(1),
            ..pause(at, paused, by)
        }
    }

    // The marks of a try's compactions are read and taken away as they are: a file that is not there is none and nothing
    // to take, and one that cannot be looked at or taken away is why, not no compactions. Fails where either takes the
    // failure as an absent file, which would count an earlier try's compactions as the next try's, or none at all.
    #[tokio::test]
    async fn marks_that_cannot_be_looked_at_or_taken_away_are_why_and_not_a_file_that_is_not_there() {
        let dir = tempfile::tempdir().expect("a directory");
        let (absent, standing) = (dir.path().join("absent"), dir.path().join("standing"));
        assert_eq!(marked(&absent).await, Ok(0));
        assert_eq!(cleared(&absent).await, Ok(()));
        std::fs::write(&standing, [1, 1, 1]).expect("marks");
        assert_eq!(marked(&standing).await, Ok(3));
        assert_eq!(cleared(&standing).await, Ok(()));
        assert_eq!(marked(&standing).await, Ok(0), "taken away");
        // A name under a file is no path at all: the system says so, and not that the file is not there.
        std::fs::write(&standing, b"").expect("a file");
        let under = standing.join("marks");
        let looked = marked(&under).await.expect_err("it cannot be looked at");
        assert!(looked.contains(&under.display().to_string()), "{looked}");
        let taken = cleared(&under).await.expect_err("it cannot be taken away");
        assert!(taken.contains(&under.display().to_string()), "{taken}");
    }

    // A message a later try of the round is told again is stored once, under a second name of the file an earlier try
    // keeps it in, while each try is counted and read back with its message as before; one told otherwise is kept in
    // a file of its own.
    #[tokio::test]
    async fn a_message_told_again_to_a_later_try_is_stored_once_and_each_try_reads_back_with_its_message() {
        let dir = tempfile::tempdir().unwrap();
        let (work, run, number) = (WorkNumber(3), RunId(7), 2);
        let base = kept::base(dir.path(), work, run, number);
        std::fs::create_dir_all(base.parent().unwrap()).unwrap();
        let told = [
            "Do the task.\n",
            "Do the task.\n",
            "Only what changed.\n",
            "Do the task.\n",
        ];
        for said in told {
            let (n, at, _) = attempt(&base).await.unwrap();
            keep_told(&base, n, &at, said).await.unwrap();
        }
        assert_eq!(attempt(&base).await.unwrap().0, 5, "each try is counted");
        let read = kept::told(dir.path(), work, run, number, &Default::default(), &programs()).unwrap();
        let messages: Vec<&str> = read.tries.iter().map(|t| t.message.as_str()).collect();
        assert_eq!(messages, told);
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let file = |n: usize| std::fs::metadata(kept::at(&base, n).0).unwrap();
            assert_eq!(file(2).ino(), file(1).ino());
            assert_eq!(file(4).ino(), file(1).ino());
            assert_ne!(file(3).ino(), file(1).ino());
            assert_eq!(file(1).nlink(), 3, "the message told three times is stored once");
        }
    }

    #[test]
    fn a_works_spend_is_counted_from_where_it_was_last_let_on_after_the_engine_paused_it() {
        let mut work = Work::default();
        assert_eq!(stretch(&work), Seq(0), "from its start");
        work.records
            .extend_pauses([pause(3, true, Pauser::Person), pause(4, false, Pauser::Person)]);
        assert_eq!(stretch(&work), Seq(0), "the owner's own pause starts nothing anew");
        work.records
            .extend_pauses([pause(6, true, Pauser::Engine), pause(8, false, Pauser::Person)]);
        assert_eq!(stretch(&work), Seq(8));
    }

    // Start all after the engine paused every work as it started, in records kept before the running scope, is no
    // letting-on after a pause of the engine's for what the work spent or failed: its history is counted from where it
    // was, as it was before the restart.
    #[test]
    fn a_work_let_on_from_a_pause_written_in_a_batch_is_counted_from_where_it_was() {
        let mut work = Work::default();
        work.records
            .extend_pauses([batched(6, true, Pauser::Engine), pause(8, false, Pauser::Person)]);
        assert_eq!(
            stretch(&work),
            Seq(0),
            "a batch of the engine's, let on, starts nothing anew"
        );
        // A pause of the engine's for a failure laid over it and let on does.
        work.records
            .extend_pauses([pause(10, true, Pauser::Engine), pause(12, false, Pauser::Person)]);
        assert_eq!(stretch(&work), Seq(12));
    }

    // What a round under way is told is in the words of the message's file: a message to its line is given as the line
    // is given it, with nothing after it that says what to do, and the owner turning to a cell before its own asks it
    // to hand in what it has.
    #[test]
    fn a_round_is_told_a_message_as_its_line_is_given_it_or_to_hand_in_what_it_has() {
        let (_, beside) = engineer();
        let telling = |hurry: bool| Telling {
            entry: "Message 4, from owner to deep_researcher. Reply now.\n\nShorter, please.".to_string(),
            block: "deep_researcher_owner_messages".into(),
            number: 2,
            versions: vec![("deep_researcher_owner_messages".into(), Seq(5))],
            hurry,
        };
        let heading = "## `deep_researcher_owner_messages`, version 2, said while this round is running\n\n\
                       Message 4, from owner to deep_researcher. Reply now.\n\nShorter, please.";
        let own = said(&beside, &telling(false), "");
        assert_eq!(own, heading);
        let hurried = said(&beside, &telling(true), "");
        assert!(hurried.starts_with(heading), "{hurried}");
        assert!(hurried.contains("hand in what you have now"), "{hurried}");
        assert!(!hurried.contains("your answer"), "{hurried}");
    }

    /// The engineer's flow as the repository defines it, and what is written beside it.
    fn engineer() -> (flow::Compiled, Beside) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
        let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
        let has = flow::Has {
            sources: names(&[
                "completion_hold",
                "reach_declaration",
                "answer",
                "asked",
                "dependencies",
                "handed_in",
                "main",
                "start",
                "running",
                "head",
                "test_times",
                "expected_files",
                "protected_reasons",
                "ahead",
                "precheck",
                "lot",
                "merge_mode",
                "merge_first",
                "fork_runs",
                "test_runs",
                "tree",
                "conversation",
                "words",
            ]),
            acts: names(&[
                "start",
                "check",
                "mergeable",
                "enter",
                "reach",
                "ahead",
                "precheck",
                "landable",
                "merge",
                "deliver",
                "prepare_completion",
                "check_completion",
                "complete_unchanged",
            ]),
            tools: names(&["fork", "item_text", "query", "run_tests", "version", "conversation"]),
            ..Default::default()
        };
        let source = flow::read(&root.join("engineer")).expect("the flow is read");
        let flow = flow::compile(&source, &has).expect("the flow compiles");
        (flow, repo_flows::beside())
    }

    // What the CI found of the tests, which the flow's file says of the block `check`, is given to the cell that is given it
    // with what each test said cut as the words of `run_tests` say, each version of it by its place, and nothing else of
    // the work is: a version with no test that said more than the words allow is not among them, and the records keep
    // every version whole.
    #[test]
    fn each_version_of_a_block_that_holds_test_results_is_given_with_what_each_test_said_cut() {
        let (flow, beside) = engineer();
        let words = beside.tools[tools::RUN_TESTS]
            .result
            .clone()
            .expect("run_tests says a result");
        let failed = |name: &str, said: &str| {
            let line = flow::agents::fill(&words.test, &[("name", name), ("became", &words.failed), ("time", "")]);
            let said = flow::system::fenced(said);
            format!("{line}\n{}", flow::agents::fill(&words.output, &[("said", &said)]))
        };
        let long = (0..20_000).map(|n| format!("state {n:05}\n")).collect::<String>();
        let long = failed("tests::a", long.trim_end());
        let (whole_long, whole_short) = (
            format!("{long}\n{}", failed("tests::b", "b panicked")),
            failed("tests::c", "c"),
        );
        let mut work = Work::default();
        for (at, content) in [(5, &whole_long), (9, &whole_short)] {
            work.contents.insert(("check".into(), Seq(at)), content.as_str().into());
        }
        work.contents
            .insert(("plan_agent".into(), Seq(6)), long.as_str().into());
        let cell = |id: &str| {
            flow.cells
                .iter()
                .find(|c| c.id == id.into())
                .expect("the cell is in the flow")
        };
        // Every version of the work, as a round may be given any of them.
        let every: BTreeSet<(BlockId, Seq)> = work.contents.keys().cloned().collect();
        let (given, added) = results_given(&flow, &work, cell("I1"), &beside, &every);
        assert_eq!(
            given.keys().collect::<Vec<_>>(),
            [&("check".into(), Seq(5))],
            "{given:?}"
        );
        assert_eq!(given.keys().collect::<Vec<_>>(), added.keys().collect::<Vec<_>>());
        let cut = &given[&("check".into(), Seq(5))];
        let added = &added[&("check".into(), Seq(5))];
        assert_eq!(added.len(), 1, "one cut added a marker: {added:?}");
        let (from, to) = added[0];
        assert!(
            cut[from..to].starts_with('\n') && cut[from..to].ends_with('\n') && cut[from..to].contains("are left out]"),
            "the place is that of the marker with its line breaks: {:?}",
            &cut[from..to]
        );
        assert!(
            cut.len() < whole_long.len() / 10 && cut.ends_with(&failed("tests::b", "b panicked")),
            "{}",
            cut.len()
        );
        assert_eq!(*cut, words.given(&whole_long));
        // A cell that is not given what the CI found of the tests is given nothing in place of any block.
        let others = flow
            .cells
            .iter()
            .filter(|c| c.given.iter().all(|g| g.block.as_str() != "check"));
        assert!(others.count() > 0);
        for other in flow
            .cells
            .iter()
            .filter(|c| c.given.iter().all(|g| g.block.as_str() != "check"))
        {
            assert!(
                results_given(&flow, &work, other, &beside, &every).0.is_empty(),
                "{:?}",
                other.id
            );
        }
        // The records hold every version as it was written.
        assert_eq!(
            *work.contents[&("check".into(), Seq(5))]
                .read()
                .expect("the text is held"),
            *whole_long
        );
    }

    #[tokio::test]
    async fn an_automatic_test_runs_entry_keeps_the_request_and_the_named_workflow_report() {
        automatic_workflow_excerpt(&"élaboration details ".repeat(60), 0).await;
    }

    #[tokio::test]
    async fn an_automatic_test_runs_entry_can_shorten_a_long_log_fence() {
        let ticks = "`".repeat(10_000);
        // The retained text needs a new fence. Both original 10,001-byte delimiters are omitted.
        automatic_workflow_excerpt(&ticks, 2 * 10_001).await;
    }

    async fn automatic_workflow_excerpt(removed_line: &str, replaced_fence_bytes: usize) {
        use crate::tools::tests::{CHECK_CONCLUSION, MIXED_REQUEST, OMITTED_CHECK_DETAIL, WORKFLOW_REPORT};

        let dir = tempfile::tempdir().unwrap();
        let (mut agents, mut round) = given_round_of(dir.path(), Work::default());
        let inner = Arc::get_mut(&mut agents.inner).unwrap();
        inner.temp = dir.path().join("temp");
        let mut settings = (*inner.settings.get()).clone();
        // The carrier keeps the message before starting the program. This test needs no agent or service.
        settings.agents.programs.get_mut("claude").unwrap().command =
            dir.path().join("absent-agent").display().to_string();
        inner.settings.set(settings);

        let request = format!("Call 1 of `run_tests`, asked as {MIXED_REQUEST}. It gave:\n");
        let check = format!(
            "The fast workflow ran on the commit abc (https://github.example/actions/runs/41): {CHECK_CONCLUSION}.\n- lint: failed (failure)\n"
        );
        let report = |body: &str| {
            format!(
                "The workflow report.yml ran on the commit abc (https://github.example/actions/runs/42): GitHub reports success.\n\
                 - report: passed\n  The step that began with the line Run ./report printed:\n  What it said:\n{}",
                flow::system::fenced(body)
            )
        };
        let lead = format!("Running Lean\n{WORKFLOW_REPORT}");
        let tail = "Lean finished reporting after reading the requested sources.";
        let removed = format!("\n{removed_line}\n");
        let marker = format!("\n[1 lines, {} bytes of what it said are left out]\n", removed.len());
        let full_report = report(&format!("{lead}{removed}{tail}"));
        let excerpt = report(&format!("{lead}{marker}{tail}"));
        let detail = "Ordinary check output for another révision of the work.\n".repeat(1_200);
        let omitted = format!("  What it said:\n```\n{OMITTED_CHECK_DETAIL}\n{detail}```\n\n");
        let entry = format!("{request}{check}{omitted}{full_report}");
        let expected = format!("{request}{check}{excerpt}");
        let block: BlockId = "test_runs".into();

        let flow = Arc::make_mut(&mut round.flow);
        // The section cutter reserves the head's final line break before replacing it with the marker's line break.
        flow.blocks.get_mut(&block).unwrap().given_bytes = std::num::NonZeroUsize::new(expected.len() + 1);
        round.cell = flow.cells.iter().find(|cell| cell.id == "T2".into()).unwrap().clone();
        let mut work = Work::default();
        engine::handle::write_version(&mut work, &block, decide::Outsider::Outside, entry.clone(), true, None);
        let at = work.tick();
        work.records.push_started(decide::Started {
            run: round.run,
            cell: round.cell.id.clone(),
            at,
            because: Vec::new(),
            basis: Default::default(),
        });

        let of = inner.of(&round.item).unwrap();
        let input = r#"{"block":"test_runs","version":1}"#;
        let result = tools::VersionWords::of(&of.beside)
            .unwrap()
            .unwrap()
            .answer(flow, &work, round.run, input);
        let call = HaltId(1);
        work.halts.insert(
            call,
            work::Halt::Asked(work::Ask::Tool {
                name: tools::VERSION.into(),
                input: input.into(),
            }),
        );
        work.results.insert(call, result.into());
        round.given = work::Given::Results(vec![call]);
        work.given.insert((round.run, round.number), round.given.clone());
        round.kept = Arc::new(work);

        let tag = git::tag(&inner.installation);
        let place = git::place(&inner.data, &tag, round.work);
        std::fs::create_dir_all(place.dir.join("design")).unwrap();
        std::fs::write(place.dir.join("AGENTS.md"), "Project guide.\n").unwrap();
        std::fs::write(place.dir.join("design/constitution.md"), "Project constitution.\n").unwrap();
        let _ = carried(&agents, &round).await;
        let kept = kept::at(&agents.inner.kept(&round), 1).0;
        let message = std::fs::read_to_string(kept).expect("the carrier prepared the round's message");
        let notice = format!(
            "({} of the {} bytes of `test_runs`, version 1, are left out above. The tool `version` gives it whole.)",
            omitted.len() + removed.len() + replaced_fence_bytes,
            entry.len(),
        );
        let excerpt = flow::system::fenced(&expected);
        assert!(
            message.contains(&excerpt),
            "the automatic entry lost the request or shortened report"
        );
        let summary = format!("{excerpt}\n\n{notice}");
        assert!(
            message.contains(&summary),
            "the omission notice must count original bytes only: {notice}"
        );

        let files = tools::files_dir(&agents.inner.temp, &tag, round.work);
        let full = files.join("1.txt");
        assert!(message.contains(&format!("The whole is in the file {}.", full.display())));
        let recovered = std::fs::read_to_string(full).expect("the file named by version holds the entry");
        assert!(recovered.ends_with(&flow::system::fenced(&entry)));
    }

    /// The repository's own declaration, `wf-agents.toml` at its root, read as the engine reads a project's.
    fn declared(beside: &Beside) -> Declaration {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let text = std::fs::read_to_string(root.join(flow::agents::DECLARATION)).expect("the declaration is read");
        Declaration::read(&text, flow::agents::DECLARATION, beside).expect("the repository's declaration is one")
    }

    /// The repository's project, with this repository's own declaration and the engineer's flow, as the round's end of a
    /// work there reads them; and the engineer's flow.
    fn of_repo(repo: &crate::git::tests::Repo) -> (Of, flow::Compiled) {
        let settings = Settings::read(include_str!("../install.sample.toml"), &programs()).expect("the sample reads");
        let (flow, beside) = engineer();
        let declaration = declared(&beside);
        let of = Of::new(
            &settings,
            repo.project.clone(),
            beside,
            declaration,
            "refs/heads/main".to_string(),
        );
        (of, flow)
    }

    // The rounds of a project take its settings and the reference of main as they stand when a round begins: the settings
    // put in force replace what a later round takes, and a round already begun keeps what it began with. Fails where
    // the rounds keep the project or the reference they were made with, or where a round begun follows a change.
    #[test]
    fn the_rounds_take_the_project_and_main_as_the_settings_put_in_force_give_them_and_a_begun_round_keeps_its_own() {
        let repo = crate::git::tests::Repo::new("true");
        let settings = Settings::read(include_str!("../install.sample.toml"), &programs()).expect("the sample reads");
        let (_, beside) = engineer();
        let declaration = declared(&beside);
        let project = Swap::new(repo.project.clone());
        let remote = Swap::new("refs/remotes/origin/main".to_string());
        let main: crate::MainOf = {
            let remote = remote.clone();
            Arc::new(move || remote.get().to_string())
        };
        let declared = Swap::new(OfDeclaration::of(&settings, &beside, declaration));
        let of = Of::following(project.clone(), beside, declared, main, Arc::default());
        let begun = of.frozen();
        remote.set("refs/remotes/upstream/main".to_string());
        let mut changed = repo.project.clone();
        changed.slots = changed.slots.map(|slots| slots + 1);
        project.set(changed);
        assert_eq!(of.main(), "refs/remotes/upstream/main");
        assert_eq!(of.project().slots, repo.project.slots.map(|slots| slots + 1));
        assert_eq!(begun.main(), "refs/remotes/origin/main");
        assert_eq!(begun.project().slots, repo.project.slots);
    }

    // Check the rules used to launch a program, including another attempt and
    // a return to ordinary work. The shared session still has one prompt and form.
    #[test]
    fn only_the_message_task_of_a_writing_line_is_read_only_on_every_attempt() {
        let repo = crate::git::tests::Repo::new("true");
        let (of, flow) = of_repo(&repo);
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let settings = Settings::read(include_str!("../install.sample.toml"), &programs()).expect("the sample reads");
        let agents = Agents::new(
            settings,
            Programs::new(programs()),
            repo.data.clone(),
            Uuid::nil(),
            BTreeMap::new(),
            Arc::new(service::KeptTokens::new()),
        );
        for (ordinary, only, testing) in [("D1", "D3", false), ("T4", "T5", true)] {
            let mut shared = None;
            for id in [ordinary, only, only, ordinary] {
                let cell = flow
                    .cells
                    .iter()
                    .find(|c| c.id.as_str() == id)
                    .expect("a task on the same line");
                let read = id == only;
                let rules = agents.inner.permissions(&of, cell, &dir, WorkNumber(1));
                assert_eq!(rules.reads_only, read, "{id}");
                let works = tools::works_dir(&std::env::temp_dir(), &git::tag(&Uuid::nil()));
                assert_eq!(Path::new(&rules.temp_dir), works.join("1"), "{id}");
                assert_eq!(cell.tests_only, !read && testing, "{id}");
                let claude = claude::permissions::Permissions::from(&rules).arguments();
                for refused in ["Edit", "Write", "Bash(git commit *)"] {
                    assert_eq!(claude.iter().any(|a| a == refused), read, "{id} {refused}");
                }
                assert_eq!(
                    codex::start::every(&rules).iter().any(|s| s.contains(":read-only")),
                    read,
                    "{id}"
                );
                assert_eq!(
                    codex::start::refusing_command(&rules, &agents.inner.guard(&of, read)).contains("git commit"),
                    read,
                    "{id}"
                );
                tools::tests::check_message_lock(&flow, cell, !read && !testing);
                let made = |what| {
                    of.begins_with(&flow, cell, &rules, &dir, what)
                        .expect("the line begins")
                };
                let pair = (made(system::Begun::System), made(system::Begun::Form));
                assert_eq!(shared.get_or_insert_with(|| pair.clone()), &pair, "{id}");
            }
        }
    }

    // A round takes the reading of the project's declaration that is current as it begins and keeps it to its end, whatever
    // a refresh of the declaration gives after; the next round takes the new one. Fails where the view a round is given
    // follows the cell. Milliseconds alone; the one test of what `Of::frozen` holds.
    #[test]
    fn a_round_keeps_the_reading_of_the_declaration_it_began_with_and_the_next_takes_the_new_one() {
        let repo = crate::git::tests::Repo::new("true");
        let (of, _) = of_repo(&repo);
        let settings = Settings::read(include_str!("../install.sample.toml"), &programs()).expect("the sample reads");
        let round = of.frozen();
        let mut later = declared(&of.beside);
        later.tree = "docs/".to_string();
        of.declared.set(OfDeclaration::of(&settings, &of.beside, later));
        assert_eq!(round.declared().declaration.tree, "design/");
        assert_eq!(of.declared().declaration.tree, "docs/");
        assert_eq!(of.frozen().declared().declaration.tree, "docs/");
    }

    /// A teller whose loop is not listened to.
    fn teller() -> Teller {
        let (to, _) = tokio::sync::mpsc::unbounded_channel();
        RoundReply::new(WorkNumber(1), RunId(7), to).teller()
    }

    /// A teller of the round of the run 7 whose loop is listened to: what it tells comes to the receiver.
    fn listened_to() -> (Teller, tokio::sync::mpsc::UnboundedReceiver<service::Message>) {
        let (to, told) = tokio::sync::mpsc::unbounded_channel();
        (RoundReply::new(WorkNumber(1), RunId(7), to).teller(), told)
    }

    /// What a round says of the head it began on, from what the loop is told, answered as the work keeps it or not.
    async fn says_began_on(
        told: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>,
        kept: bool,
    ) -> (RunId, usize, Option<String>) {
        let message = told.recv().await.expect("the round says the head it began on");
        let service::Message::HappenedAndKept {
            event: engine::Event::BeganOn { run, round, head },
            kept: reply,
            ..
        } = message
        else {
            panic!("the round says something else");
        };
        reply.send(kept).expect("the round waits for the answer");
        (run, round, head)
    }

    // A round of a line of tests begins on the branch as it stands, which no version of the head the records hold
    // says while another cell's commits wait to be handed in; it says so to the loop, and goes on only once the work
    // has kept it, so that a program's own commits are never counted into where it began.
    #[tokio::test]
    async fn a_first_round_of_a_line_of_tests_begins_on_the_branch_as_it_stands_and_waits_for_the_work_to_keep_it() {
        use crate::git::tests::{commit, starts};
        let repo = crate::git::tests::Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WorkNumber(1)), "main", "main", ()).await;
        let place = started.expect("the work starts").place;
        commit(&place.dir, "lib.rs", "pub fn greet() {}\n");
        // A merge of main on top, which the work's head leaves out, is part of what the round is handed.
        commit(&repo.project.repo, "elsewhere.txt", "Main's.\n");
        crate::git::tests::run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
        let on_the_branch = Some(crate::git::tests::run(&place.dir, &["rev-parse", "HEAD"]));
        let (teller, mut told) = listened_to();
        let work = Work::default();
        let at = (&work, RunId(7), 1);
        let begins = kept_start(&place, at, true, &teller);
        let both = async { tokio::join!(begins, says_began_on(&mut told, true)) };
        let ((kept, said), starts) = starts::counted(&repo, both).await;
        assert_eq!(kept, Ok(on_the_branch.clone()));
        assert_eq!(said, (RunId(7), 1, on_the_branch));
        // The branch is read once.
        starts::made(&starts, &[("git read", 1)]);
        assert!(told.try_recv().is_err(), "it said it once");
    }

    // A round the work holds the head of already, as one given again after the engine ended, reads nothing and says
    // nothing; a try with none is refused; the work that does not keep it fails the round.
    #[tokio::test]
    async fn a_round_the_work_holds_the_head_of_reads_nothing_and_one_the_work_does_not_keep_is_refused() {
        let repo = crate::git::tests::Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WorkNumber(1)), "main", "main", ()).await;
        let place = started.expect("the work starts").place;
        let (teller, mut told) = listened_to();
        let mut work = Work::default();
        work.records.extend_rounds([decide::Round {
            run: RunId(7),
            at: Seq(2),
        }]);
        work.began_on = vec![work::BeganOn {
            at: Seq(3),
            run: RunId(7),
            round: 1,
            head: Some("abc".to_string()),
        }]
        .into();
        let kept = kept_start(&place, (&work, RunId(7), 1), true, &teller).await;
        assert_eq!(kept, Ok(Some("abc".to_string())), "the work's own entry");
        assert!(told.try_recv().is_err(), "nothing is said of a round the work holds");
        // The work does not keep it.
        let refused = kept_start(&place, (&work, RunId(7), 2), true, &teller);
        let (refused, _) = tokio::join!(refused, says_began_on(&mut told, false));
        assert_eq!(refused, Err("the engine did not keep it".to_string()));
        // A try the engine that ended left has its round's entry; one with none is of a program begun before heads were
        // kept, and has no head to be counted from: it is refused, and nothing is said.
        let left = kept_start(&place, (&work, RunId(7), 2), false, &teller).await;
        assert!(matches!(&left, Err(why) if why.contains("no record")), "{left:?}");
        assert!(told.try_recv().is_err());
    }

    // A round of a run that began before heads were kept, the round before it without an entry, begins on the branch as
    // it stands and says so, as the run's first round does: its head is kept, and what the earlier rounds were counted
    // from is none of it. Fails where it is left without a head, or read from the records' latest version.
    #[tokio::test]
    async fn a_round_of_a_run_that_began_before_heads_were_kept_begins_on_the_branch_as_it_stands() {
        use crate::git::tests::commit;
        let repo = crate::git::tests::Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WorkNumber(1)), "main", "main", ()).await;
        let place = started.expect("the work starts").place;
        commit(&place.dir, "lib.rs", "pub fn greet() {}\n");
        let on_the_branch = Some(head::tip(&place).await.expect("the branch is read"));
        let (teller, mut told) = listened_to();
        let mut work = Work::default();
        work.records.extend_rounds((1..=2).map(|n| decide::Round {
            run: RunId(7),
            at: Seq(n),
        }));
        let begins = kept_start(&place, (&work, RunId(7), 3), true, &teller);
        let (kept, said) = tokio::join!(begins, says_began_on(&mut told, true));
        assert_eq!(kept, Ok(on_the_branch.clone()));
        assert_eq!(said, (RunId(7), 3, on_the_branch));
    }

    /// The work started in the repository, its branch's head a merge of main made by an agent, whose two parents each
    /// changed `greeting.txt`, the work's side these files too: the read of the work's head works out that merge with
    /// `merge-tree`.
    fn merged_by_hand(repo: &crate::git::tests::Repo, files: &[&str]) -> git::Place {
        use crate::git::tests::{commit, run};
        let place = repo.place(WorkNumber(1));
        let dir = &place.dir;
        run(
            &repo.project.repo,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                &place.branch,
                &dir.display().to_string(),
                "main",
            ],
        );
        for file in files {
            commit(dir, file, "Written.\n");
        }
        commit(dir, "greeting.txt", "Hello, you.\n");
        commit(&repo.project.repo, "greeting.txt", "Good day.\n");
        run(dir, &["merge", "-q", "-s", "ours", "-m", "Take main in", "main"]);
        place
    }

    // The read of the work's head as a round ends works out a merge on the branch with `merge-tree`, which runs a merge
    // driver the repository's configuration and attributes name, whatever the settings every git command is given. The
    // round's agent could have named one until its round ended: the configuration is refused before the read, and the
    // driver does not run.
    #[tokio::test]
    async fn a_merge_driver_named_in_the_round_refuses_the_read_at_its_end_and_runs_nothing() {
        use crate::git::tests::{Repo, marking, run};
        let repo = Repo::new("true");
        let place = merged_by_hand(&repo, &[]);
        let (program, marked) = (repo.data.join("driver"), repo.data.join("driver-ran"));
        marking(&program, &marked);
        std::fs::write(repo.project.repo.join(".git/info/attributes"), "* merge=x\n").unwrap();
        run(
            &repo.project.repo,
            &["config", "merge.x.driver", &program.display().to_string()],
        );
        let (of, flow) = of_repo(&repo);
        let reading = branch::Reading {
            tree: of.declared().declaration.tree.clone(),
            main: of.main(),
            paths: Default::default(),
            identity: of.project().identity.clone(),
        };
        let mut looking = branch::Looking::of(&flow, &Work::default(), reading, None);
        let read = read_at_the_end(&of.project(), &place, &mut looking, false, &teller()).await;
        let refused = read.expect_err("the read is refused");
        assert!(refused.contains("merge.x.driver"), "{refused}");
        assert!(!marked.exists(), "the merge driver was run");
    }

    // A round begun anew of a cell on a line that follows main has the work's directory moved to main's head, and never
    // takes main in by a merge, whatever the cell's own key says, since the work has no branch; a cell that does not
    // follow main takes main in where it says so, as before, and does nothing with main where it does not.
    #[test]
    fn a_cell_that_follows_main_never_takes_main_in_and_one_that_does_not_takes_it_in_as_before() {
        let (flow, _) = engineer();
        let taking = (flow.cells.iter())
            .find(|cell| cell.takes_main)
            .expect("a cell of the engineer's flow takes main in");
        assert_eq!(WithMain::of(taking), WithMain::TakesIn);
        let following = flow::CellSpec {
            follows_main: true,
            ..taking.clone()
        };
        assert_eq!(WithMain::of(&following), WithMain::Follows);
        let neither = (flow.cells.iter())
            .find(|cell| !cell.takes_main && !cell.follows_main)
            .expect("a cell of the engineer's flow does neither");
        assert_eq!(WithMain::of(neither), WithMain::Nothing);
    }

    // A run's first round reads the work's head as it begins, main taken in, which works out the agent's merge of main
    // with `merge-tree` and so runs a merge driver the configuration names. Where the take-in was read back from what
    // an engine that stopped kept, nothing has looked at the configuration since: it is refused before the read, and
    // the driver does not run.
    #[tokio::test]
    async fn a_merge_driver_named_before_a_take_in_read_back_refuses_the_read_as_the_run_begins() {
        use crate::git::tests::{Repo, marking, run};
        let repo = Repo::new("true");
        let place = merged_by_hand(&repo, &[]);
        let (program, marked) = (repo.data.join("driver"), repo.data.join("driver-ran"));
        marking(&program, &marked);
        std::fs::write(repo.project.repo.join(".git/info/attributes"), "* merge=x\n").unwrap();
        run(
            &repo.project.repo,
            &["config", "merge.x.driver", &program.display().to_string()],
        );
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), Work::default());
        let kept = catch_up::kept_at(dir.path(), round.work, round.run);
        std::fs::create_dir_all(kept.parent().unwrap()).unwrap();
        let took_in = r#"{"name":"main","outcome":{"outcome":"took_in","main":"beef","merge":"c0ffee"}}"#;
        std::fs::write(&kept, took_in).unwrap();
        let (of, flow) = of_repo(&repo);
        let (_, refused_now) = (agents.inner.caught_up(&round, &place, &of).await)
            .expect("the take-in is read back")
            .expect("it was kept");
        assert!(!refused_now, "a take-in read back looked at no configuration now");
        let reading = branch::Reading {
            tree: of.declared().declaration.tree.clone(),
            main: of.main(),
            paths: Default::default(),
            identity: of.project().identity.clone(),
        };
        let mut looking = branch::Looking::of(&flow, &Work::default(), reading, None);
        let read = read_at_the_start(&of.project(), &place, &mut looking, refused_now, &teller()).await;
        assert!(!marked.exists(), "the merge driver was run");
        let refused = read.expect_err("the read is refused");
        assert!(refused.contains("merge.x.driver"), "{refused}");
    }

    // A return that asks for calls ends its run, and their results enter a run of their own, at its first round. Main
    // has moved since the work started: that round takes nothing in, so the head stays the commit the calls ran on, and
    // a round given its task takes it in. A later run of the cell leaves main out. Fails where the first or the last
    // moves the branch.
    #[tokio::test]
    async fn a_run_entered_for_the_results_of_calls_takes_nothing_of_main_in() {
        use crate::git::tests::{Repo, commit, run};
        let repo = Repo::new("true");
        let place = repo.place(WorkNumber(1));
        let worktree = place.dir.display().to_string();
        run(
            &repo.project.repo,
            &["worktree", "add", "-q", "-b", &place.branch, &worktree, "main"],
        );
        commit(&repo.project.repo, "greeting.txt", "Good day.\n");
        let head = || run(&place.dir, &["rev-parse", "HEAD"]);
        let began = head();
        let dir = tempfile::tempdir().unwrap();
        let (agents, mut round) = given_round_of(dir.path(), Work::default());
        let (of, _) = of_repo(&repo);
        round.given = work::Given::Results(vec![HaltId(1)]);
        let caught = agents.inner.caught_up(&round, &place, &of).await.expect("caught up");
        assert_eq!(head(), began, "main was taken in");
        assert!(caught.is_none(), "{caught:?}");
        round.given = work::Given::Task;
        let (caught, _) = (agents.inner.caught_up(&round, &place, &of).await)
            .expect("caught up")
            .expect("main is taken in");
        assert!(matches!(caught.outcome, catch_up::Outcome::TookIn { .. }), "{caught:?}");
        assert_ne!(head(), began);
        // Main has moved again as a later run of the same cell starts: it is left out.
        commit(&repo.project.repo, "greeting.txt", "Good evening.\n");
        let held = head();
        let mut kept = Work::default();
        kept.records.push_started(decide::Started {
            run: round.run,
            cell: round.cell.id.clone(),
            at: Seq(1),
            because: Vec::new(),
            basis: Default::default(),
        });
        round.kept = Arc::new(kept);
        round.run = RunId(round.run.0 + 1);
        let (caught, _) = (agents.inner.caught_up(&round, &place, &of).await)
            .expect("caught up")
            .expect("main is tried");
        assert!(
            matches!(caught.outcome, catch_up::Outcome::LeftOut { .. }),
            "{caught:?}"
        );
        assert_eq!(head(), held, "main was merged");
    }

    // The check before the merge holds the work to the lists of changed files: a list its judge has not dealt with,
    // written by the check's own read of the branch, holds it, and a change with no reason writes no list to hold it to.
    // Fails where the check would pass over a list that no review has seen.
    #[tokio::test]
    async fn a_list_no_review_has_dealt_with_holds_the_check() {
        use crate::git::tests::{Repo, commit, run};
        let repo = Repo::new("true");
        std::fs::create_dir_all(repo.project.repo.join("data")).unwrap();
        commit(&repo.project.repo, "data/a.txt", "one\n");
        let place = crate::git::start(&repo.project, &repo.place(store::WorkNumber(1)), "main", "main", ())
            .await
            .unwrap()
            .place;
        let head = commit(&place.dir, "data/a.txt", "two\n");
        let base = run(&repo.project.repo, &["rev-parse", "main"]);
        let change = crate::file_changes::change(&place, &base, &head, &["data/".to_string()])
            .await
            .unwrap();
        let (of, flow) = of_repo(&repo);
        let reading = || branch::Reading {
            tree: of.declared().declaration.tree.clone(),
            main: of.main(),
            paths: crate::reasons::Paths {
                expected: vec!["data/".to_string()],
                ..Default::default()
            },
            identity: of.project().identity.clone(),
        };
        let check = decide::CellId::from("M5");
        let mut looking = branch::Looking::of(&flow, &Work::default(), reading(), None);
        looking.read(&place).await.unwrap();
        assert!(
            !looking.unreviewed_lists(&flow, &Work::default(), &check),
            "no list is written"
        );

        let explained = work::Explained {
            why: "The plan says two.".to_string(),
            told: serde_json::to_string(&change.files[0].told).unwrap(),
            worktree: None,
        };
        let mut work = Work::default();
        crate::reasons::tests::came_back(
            &mut work,
            decide::RunId(1),
            work::Back::Returned {
                dealt_with: Vec::new(),
                handed: Vec::new(),
                asks: Vec::new(),
                found: Vec::new(),
                said: Default::default(),
                engine: Vec::new(),
                waits_for: None,
                read: Vec::new(),
                seen: Vec::new(),
                expected: [("data/a.txt".to_string(), explained)].into(),
                protected_reasons: Default::default(),
                branch_tree: None,
            },
        );
        let mut looking = branch::Looking::of(&flow, &work, reading(), None);
        looking.read(&place).await.unwrap();
        assert!(looking.unreviewed_lists(&flow, &work, &check));

        // A round that only reads was told the lists with its read, so its end starts git for nothing; a writing round's
        // end compares them again, from the main the head holds, one raw diff of the expected values and the diff of the
        // file it lists.
        let mut came = Came::default();
        let end = looking.lists_handed_in(&place, true, &mut came);
        let (ended, starts) = crate::git::tests::starts::counted(&repo, end).await;
        ended.unwrap();
        crate::git::tests::starts::made(&starts, &[]);
        let end = looking.lists_handed_in(&place, false, &mut came);
        let (ended, starts) = crate::git::tests::starts::counted(&repo, end).await;
        ended.unwrap();
        crate::git::tests::starts::made(&starts, &[("git read", 3)]);
        assert!(came.read.is_empty(), "the list says what it said");
    }

    async fn batch_answer(repo: &crate::git::tests::Repo, round: &service::Round, block: &str, content: &str) -> Came {
        let (of, _) = of_repo(repo);
        let cell = round
            .flow
            .cells
            .iter()
            .find(|c| c.line.as_deref() == Some("mender"))
            .unwrap();
        let mut came = Came::hands_in(vec![work::Handed {
            block: block.into(),
            content: content.into(),
            matters: true,
            value: None,
        }]);
        looks_at_the_end(
            &of.frozen(),
            &repo.place(WorkNumber(1)),
            (&round.flow, cell, &round.kept),
            &mut came,
            (&BTreeMap::new(), &BTreeMap::new()),
            Vec::new(),
        )
        .await
        .unwrap();
        came
    }

    #[tokio::test]
    async fn batch_dialogue_alone_must_leave_the_checked_tip_unchanged() {
        let (repo, round, _) = crate::acts::ends::three_works().await;
        let answer = batch_answer(&repo, &round, "mend_talk", "It holds.").await;
        assert!(answer.found.is_empty(), "{answer:?}");
        let tip = crate::acts::ends::repair(&repo.place(WorkNumber(1)).dir, "more", "fix", "W11");
        let changed = batch_answer(&repo, &round, "mend_talk", "Fixed.").await;
        assert!(
            changed
                .found
                .iter()
                .any(|f| matches!(f,Unmet::Unreadable{why} if why.contains("branch changed")))
        );
        let fixed = batch_answer(&repo, &round, "mend", "done Fixed.").await;
        assert!(fixed.found.is_empty(), "{fixed:?}");
        assert_eq!(fixed.writes[0].content, format!("{tip}\ndone Fixed."));
    }

    #[tokio::test]
    async fn batch_mender_answers_only_for_changes_since_assembly() {
        use crate::git::tests::commit;
        use driver::mq;
        let (repo, mut round, _) = crate::acts::ends::three_works().await;
        let dir = repo.place(WorkNumber(1)).dir;
        let mut parts = mq::parts(&round.flow, &round.kept).unwrap().unwrap();
        parts.tip = commit(&dir, "AGENTS.md", "Approved on a member.");
        parts.steps.last_mut().unwrap().commit = parts.tip.clone();
        crate::acts::ends::write_outside(Arc::make_mut(&mut round.kept), "parts", &mq::encode(&parts));
        let nothing = batch_answer(&repo, &round, "mend", "done").await;
        assert!(!nothing.found.is_empty(), "a mend that is done holds a commit");
        let waited = mq::Parts {
            asked: true,
            ..parts.clone()
        };
        crate::acts::ends::write_outside(Arc::make_mut(&mut round.kept), "parts", &mq::encode(&waited));
        let nothing = batch_answer(&repo, &round, "mend", "done").await;
        assert!(
            nothing.found.is_empty(),
            "an answer may leave nothing to commit: {nothing:?}"
        );
        crate::acts::ends::write_outside(Arc::make_mut(&mut round.kept), "parts", &mq::encode(&parts));
        crate::acts::ends::repair(&dir, "other", "Fix.", "W11");
        let fixed = batch_answer(&repo, &round, "mend", "done Fixed.").await;
        assert!(fixed.engine.is_empty() && fixed.found.is_empty(), "{fixed:?}");
        crate::acts::ends::repair(&dir, "AGENTS.md", "Changed by the mender.", "W11");
        let refused = batch_answer(&repo, &round, "mend", "done Fixed.").await;
        assert!(
            refused
                .found
                .iter()
                .any(|f| matches!(f,Unmet::Unreadable{why} if why.contains("AGENTS.md")))
        );
    }

    #[tokio::test]
    async fn batch_mender_hands_in_the_branch_in_the_form_of_the_rules() {
        use crate::acts::ends::{assembled, batch_of, merge, repair};
        use crate::git::tests::{commit, run};
        let (repo, mut round) = batch_of(&[(11, "a", "11"), (12, "a", "12"), (13, "a", "13")]).await;
        let (parts, _) = assembled(&repo, &mut round).await;
        let dir = repo.place(WorkNumber(1)).dir;
        let [second, third] = &parts.left[..] else {
            panic!("{parts:?}")
        };
        let reset = || run(&dir, &["reset", "-q", "--hard", &parts.tip]);
        let refused = async |said: &str| {
            let came = batch_answer(&repo, &round, "mend", "done").await;
            let found = |f: &Unmet| matches!(f, Unmet::Unreadable { why } if why.contains(said));
            assert!(came.found.iter().any(found), "{said}: {came:?}");
        };
        merge(&dir, third, "a", "11 and 13");
        refused("Merge W12 (Item: 112): <title>").await;
        reset();
        merge(&dir, second, "a", "11 and 12");
        refused("Merge W13 (Item: 113): <title>").await;
        merge(&dir, third, "a", "all");
        run(&dir, &["commit", "-q", "--amend", "-m", "Join"]);
        refused("Merge W13 (Item: 113): <title>").await;
        run(
            &dir,
            &["commit", "-q", "--amend", "-m", "Merge W13 (Item: 113): Change"],
        );
        std::fs::write(dir.join("other"), "x").unwrap();
        run(&dir, &["add", "other"]);
        run(&dir, &["commit", "-q", "--amend", "--no-edit"]);
        refused("not in conflict").await;
        reset();
        merge(&dir, second, "a", "11 and 12");
        merge(&dir, third, "a", "all");
        commit(&dir, "other", "x");
        refused("needs the line `Touches: `").await;
        run(&dir, &["reset", "-q", "--hard", "HEAD~1"]);
        repair(&dir, "other", "x", "W99");
        refused("needs the line `Touches: `").await;
        run(&dir, &["reset", "-q", "--hard", "HEAD~1"]);
        let fixed = repair(&dir, "other", "x", "W11 main");
        let came = batch_answer(&repo, &round, "mend", "done").await;
        assert!(came.found.is_empty(), "{came:?}");
        assert!(came.writes[0].content.contains(&fixed));
        run(&dir, &["checkout", "-q", "-b", "side", "HEAD~1"]);
        commit(&dir, "aside", "y");
        run(&dir, &["checkout", "-q", "-"]);
        run(&dir, &["merge", "-q", "--no-ff", "-m", "More", "side"]);
        refused("no ordinary commit").await;
    }

    // How often a writing round's end starts git, in the order it asks: the configuration, then the branch read for the
    // engineer's flow's design tree and the work's head, the agent's merge of main on the branch worked out; then where
    // the branch left main, the protected paths of this repository's declaration with one file of them changed, what
    // agents are sent of it before and after and of its path (three starts, its path having a ceiling), its expected
    // values with none changed, the design tree's forms, who made each commit the branch holds and main does not, and what
    // the worktree holds uncommitted.
    #[tokio::test]
    async fn a_writing_rounds_end_starts_git_this_often() {
        use crate::git::tests::Repo;
        let repo = Repo::new("true");
        let place = merged_by_hand(&repo, &["AGENTS.md"]);
        let (of, flow) = of_repo(&repo);
        let cell = (flow.cells.iter())
            .find(|c| !c.reads_only && !c.tests_only)
            .expect("the flow has a cell that writes")
            .clone();
        let reading = branch::Reading {
            tree: of.declared().declaration.tree.clone(),
            main: of.main(),
            paths: Default::default(),
            identity: of.project().identity.clone(),
        };
        let kept = Work::default();
        let mut looking = branch::Looking::of(&flow, &kept, reading, None);
        let mut came = Came::default();
        // The return says why of the protected file it changes, so that the round's end finds nothing wrong with it.
        let reasons = BTreeMap::from([("AGENTS.md".to_string(), "It must.".to_string())]);
        let end = async {
            read_at_the_end(&of.project(), &place, &mut looking, false, &teller()).await?;
            looks_at_the_end(
                &of.frozen(),
                &place,
                (&flow, &cell, &kept),
                &mut came,
                (&reasons, &BTreeMap::new()),
                Vec::new(),
            )
            .await
        };
        let (ended, starts) = crate::git::tests::starts::counted(&repo, end).await;
        ended.expect("the round's end looks");
        assert!(came.found.is_empty(), "{came:?}");
        crate::git::tests::starts::made(&starts, &[("git read", 18), ("git change", 1)]);
    }

    // A round's end that finds the work's change to the project's declaration one the engine that is running cannot use
    // asks the owner about the file, with why beside the file's change, in the engine's words, where the round is run with
    // a reading of the declaration that holds the judge the project's refresh gives; and asks the same question without
    // the note where it holds none. Fails where the round's end gives the look at the protected paths no judge. Well under
    // a second alone; the one test of the round's end taking the judge from the reading it was run with.
    #[tokio::test]
    async fn a_rounds_end_asks_the_owner_of_a_change_to_the_declaration_the_running_engine_cannot_use_with_why() {
        use crate::git::tests::{Repo, commit};
        let repo = Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WorkNumber(1)), "main", "main", ()).await;
        let place = started.expect("the work starts").place;
        let (of, flow) = of_repo(&repo);
        let settings = Settings::read(include_str!("../install.sample.toml"), &programs()).expect("the sample reads");
        let given = |judging| OfDeclaration {
            judging,
            ..OfDeclaration::of(&settings, &of.beside, declared(&of.beside))
        };
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let good = std::fs::read_to_string(root.join(flow::agents::DECLARATION)).expect("the declaration is read");
        commit(
            &place.dir,
            flow::agents::DECLARATION,
            &format!("{good}\n[nonsense]\nkey = 1\n"),
        );
        let cell = (flow.cells.iter())
            .find(|c| !c.reads_only && !c.tests_only)
            .expect("the flow has a cell that writes")
            .clone();
        let reasons = BTreeMap::from([(flow::agents::DECLARATION.to_string(), "A table.".to_string())]);
        let kept = Work::default();
        let nothing = BTreeMap::new();
        let asked = async |of: &Frozen| {
            let mut came = Came::default();
            let ends = Vec::new();
            let looked = looks_at_the_end(of, &place, (&flow, &cell, &kept), &mut came, (&reasons, &nothing), ends);
            looked.await.expect("the round's end looks");
            match came.engine.as_slice() {
                [work::Question::Asked { ask, .. }] => ask.clone(),
                other => panic!("one question is asked: {other:?}"),
            }
        };
        let lead = of
            .beside
            .asks
            .protected
            .declaration_unusable
            .split("{why}")
            .next()
            .unwrap()
            .to_string();
        assert!(!lead.is_empty());
        // A reading that holds the judge: the question has the note, with why.
        of.declared.set(given(Some(crate::refresh::judging_for(&repo.project))));
        let ask = asked(&of.frozen()).await;
        assert!(ask.contains(&lead) && ask.contains("nonsense"), "{ask}");
        // The same change under a reading that holds none is asked without it.
        of.declared.set(given(None));
        let ask = asked(&of.frozen()).await;
        assert!(!ask.contains(&lead), "{ask}");
    }

    // A change to a protected file the owner turned down, left as it was, sends back the return of the cell the flow
    // names for what the engine asks, and asks nothing; another cell that may change the work is not sent back. Fails
    // where the round's end does not tell the look which cell it is, or drops what the look finds.
    #[tokio::test]
    async fn a_rounds_end_sends_back_the_cell_the_answer_runs_for_a_change_turned_down_and_another_cell_not() {
        use crate::git::tests::{Repo, commit};
        let repo = Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WorkNumber(1)), "main", "main", ()).await;
        let place = started.expect("the work starts").place;
        // A protected file with no ceiling, so that the owner is asked of any change of it.
        let file = ".github/workflows/ci.yml";
        std::fs::create_dir_all(place.dir.join(".github/workflows")).unwrap();
        commit(&place.dir, file, "on: push\n");
        let (of, flow) = of_repo(&repo);
        let asks_in = flow.engine_asks_in.clone().expect("the flow names the cell");
        let cell = |answers: bool| {
            (flow.cells.iter())
                .find(|c| !c.reads_only && !c.tests_only && (c.id == asks_in) == answers)
                .expect("the flow has a cell that writes besides the one asked in")
                .clone()
        };
        let reasons = BTreeMap::from([(file.to_string(), "It must.".to_string())]);
        let nothing = BTreeMap::new();
        let found = async |cell: &flow::CellSpec, kept: &Work, mut came: Came| {
            let ends = Vec::new();
            let frozen = of.frozen();
            let looked = looks_at_the_end(
                &frozen,
                &place,
                (&flow, cell, kept),
                &mut came,
                (&reasons, &nothing),
                ends,
            );
            looked.await.expect("the round's end looks");
            (came.engine, came.found)
        };
        let (asked, _) = found(&cell(true), &Work::default(), Came::default()).await;
        let take_back = 2;
        assert_ne!(take_back, of.beside.asks.protected.merges);
        let kept = crate::protected::tests::asked_with(asked[0].clone(), Some(take_back));
        let refused = Unmet::Refused { path: file.to_string() };
        let hands_in = found(&cell(true), &kept, Came::default()).await;
        assert_eq!(hands_in, (Vec::new(), vec![refused]));
        let asks = found(&cell(true), &kept, Came::asks(asking())).await;
        assert_eq!(asks, (Vec::new(), Vec::new()), "a return that asks for calls");
        let other = found(&cell(false), &kept, Came::default()).await;
        assert_eq!(other, (Vec::new(), Vec::new()));
    }

    // A protected file that one of two commits of main the branch holds changed, neither holding the other, is no change
    // of the work's, so a round's end asks no reason for it and sends nothing back. Fails where the look takes one of the
    // two for the main the branch holds.
    #[tokio::test]
    async fn a_protected_file_one_of_two_commits_of_main_changed_is_no_change_of_the_work() {
        use crate::git::tests::{Repo, two_of_main_with};
        let repo = Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WorkNumber(1)), "main", "main", ()).await;
        let place = started.expect("the work starts").place;
        two_of_main_with(&repo.project.repo, &place.dir, "AGENTS.md");
        let (of, flow) = of_repo(&repo);
        let cell = (flow.cells.iter())
            .find(|c| !c.reads_only && !c.tests_only)
            .expect("the flow has a cell that writes");
        let (kept, nothing) = (Work::default(), BTreeMap::new());
        let mut came = Came::default();
        let frozen = of.frozen();
        let given = (&nothing, &nothing);
        let looked = looks_at_the_end(&frozen, &place, (&flow, cell, &kept), &mut came, given, Vec::new());
        looked.await.expect("the round's end looks");
        assert_eq!((came.engine, came.found), (Vec::new(), Vec::new()));
    }

    // A round's end of a line that may change the work names each commit of the branch that main does not hold and that
    // another made, with who wrote and who committed it, whether its return hands in or asks for calls, which could
    // push it; a commit by another on main is not named, and a line that only reads is not looked at. Fails where the
    // round's end looks at no commit, looks only at a return that hands in, or holds a line that only reads to it.
    #[tokio::test]
    async fn a_rounds_end_names_each_commit_by_another_the_branch_holds_on_a_line_that_may_change_the_work() {
        use crate::git::tests::{Repo, commit, run, tester};
        let repo = Repo::new("true");
        let as_other = ["-c", "user.name=Other", "-c", "user.email=other@example.com"];
        let empty = ["commit", "-q", "--allow-empty", "-m"];
        run(&repo.project.repo, &[&as_other[..], &empty[..], &["Main's"]].concat());
        let started = git::start(&repo.project, &repo.place(WorkNumber(1)), "main", "main", ()).await;
        let place = started.expect("the work starts").place;
        commit(&place.dir, "mine.txt", "Mine.\n");
        run(&place.dir, &[&as_other[..], &empty[..], &["Another's"]].concat());
        let theirs = run(&place.dir, &["rev-parse", "HEAD"]);
        let (of, flow) = of_repo(&repo);
        let cell = |reads_only: bool| {
            (flow.cells.iter())
                .find(|c| c.reads_only == reads_only && !c.tests_only)
                .expect("the flow has a cell that writes and one that only reads")
                .clone()
        };
        let kept = Work::default();
        let found = async |cell: &flow::CellSpec, mut came: Came| {
            let ends = Vec::new();
            let frozen = of.frozen();
            let nothing = BTreeMap::new();
            let given = (&nothing, &nothing);
            let looked = looks_at_the_end(&frozen, &place, (&flow, cell, &kept), &mut came, given, ends).await;
            looked.expect("the round's end looks");
            came.found
        };
        let other = "Other <other@example.com>".to_string();
        let named = vec![Unmet::NotByIdentity {
            commit: theirs,
            author: other.clone(),
            committer: other,
            identity: tester().written(),
        }];
        assert_eq!(
            found(&cell(false), Came::default()).await,
            named,
            "a return that hands in"
        );
        assert_eq!(
            found(&cell(false), Came::asks(asking())).await,
            named,
            "a return that asks for calls"
        );
        assert_eq!(
            found(&cell(true), Came::default()).await,
            Vec::new(),
            "a line that only reads"
        );
    }

    /// The file of this repository's expected values that the tests of the look at them change.
    const VALUES: &str = "crates/carry/tests/fixtures/values.txt";

    /// What a return says of why the work changes [`VALUES`].
    const SAID: &[(&str, &str)] = &[(VALUES, "The plan says 2.")];

    /// A work started on a repository whose main holds [`VALUES`], with the project and the engineer's flow of this
    /// repository, where the look at the expected values is made as a writing round ends.
    struct Expecting {
        /// Keeps the repository and its data directory for as long as the work is looked at.
        _repo: crate::git::tests::Repo,
        place: git::Place,
        of: Of,
        flow: flow::Compiled,
        base: String,
    }

    impl Expecting {
        async fn start() -> Expecting {
            use crate::git::tests::{Repo, commit};
            let repo = Repo::new("true");
            let file = repo.project.repo.join(VALUES);
            let parent = file.parent().expect("the file is in a directory");
            std::fs::create_dir_all(parent).unwrap();
            commit(&repo.project.repo, VALUES, "1\n");
            let work = repo.place(WorkNumber(1));
            let started = git::start(&repo.project, &work, "main", "main", ()).await.unwrap();
            let place = started.place;
            let branch = place.reference();
            let args = ["merge-base", "main", branch.as_str()];
            let base = git::git(Git::Read, &repo.project.repo, &args).await.unwrap();
            let (of, flow) = of_repo(&repo);
            Expecting {
                _repo: repo,
                place,
                of,
                flow,
                base,
            }
        }

        /// The work's branch holds this text in [`VALUES`], committed.
        fn change_to(&self, text: &str) {
            crate::git::tests::commit(&self.place.dir, VALUES, text);
        }

        /// What the look at the expected values finds and hands in as a round ends, the work being as `kept` has it:
        /// the return says `given` of why, and `asks` are the calls it asks for.
        async fn look(&self, kept: &Work, given: &[(&str, &str)], asks: Vec<work::Ask>) -> Came {
            let said = |said: &[(&str, &str)]| -> BTreeMap<String, String> {
                (said.iter())
                    .map(|(path, why)| (path.to_string(), why.to_string()))
                    .collect()
            };
            let given = said(given);
            let mut came = Came::asks(asks);
            let declared = self.of.declared();
            let paths = declared.declaration.expected();
            let reading = branch::Reading {
                tree: declared.declaration.tree.clone(),
                main: self.of.frozen().main(),
                paths: crate::reasons::Paths {
                    expected: paths.to_vec(),
                    ..Default::default()
                },
                identity: self.of.project().identity.clone(),
            };
            let mut looking = branch::Looking::of(&self.flow, kept, reading, None);
            came.read = looking.handed_in(&self.place).await.expect("the branch is read");
            let at = (self.base.as_str(), paths);
            let looked = look_at_the_expected(&self.place, kept, &mut came, &given, at, None).await;
            looked.expect("the look is made");
            let listed = looking.lists_handed_in(&self.place, false, &mut came).await;
            listed.expect("the lists are made");
            came
        }

        /// What the datum says where no file of the expected values is changed.
        fn none(&self) -> String {
            let id = BlockId::from("expected_files");
            let datum = self.flow.blocks.get(&id).expect("the flow has the datum");
            datum.writes.must("none").to_string()
        }
    }

    /// The work as its records keep these versions of the datum `expected_files`, in order, and the return `came`
    /// kept, where there is one: the first version is written at 1.
    fn keeping(versions: &[&str], came: Option<&Came>) -> Work {
        use decide::{Outsider, Written};
        let mut work = Work::default();
        let block = BlockId::from("expected_files");
        for (n, text) in versions.iter().enumerate() {
            let at = Seq(n as u64 + 1);
            work.contents.insert((block.clone(), at), (*text).into());
            work.records.push_written(Written {
                block: block.clone(),
                by: Outsider::Outside,
                matters: true,
                value: None,
                said_to: None,
                exchange: None,
                empty: false,
                at,
            });
        }
        if let Some(came) = came {
            crate::reasons::tests::came_back(
                &mut work,
                RunId(1),
                Back::Returned {
                    dealt_with: Vec::new(),
                    handed: Vec::new(),
                    asks: Vec::new(),
                    found: Vec::new(),
                    said: Default::default(),
                    engine: Vec::new(),
                    waits_for: None,
                    read: Vec::new(),
                    seen: Vec::new(),
                    expected: came.expected.clone(),
                    protected_reasons: Default::default(),
                    branch_tree: None,
                },
            );
        }
        work
    }

    /// The text of each version of the datum that the look hands in.
    fn handed(came: &Came) -> Vec<&str> {
        let datum = |h: &&work::Handed| h.block.as_str() == "expected_files";
        let read = came.read.iter().filter(datum);
        read.map(|h| h.content.as_str()).collect()
    }

    /// The calls a return that only asks for them asks for.
    fn asking() -> Vec<work::Ask> {
        let tests = work::Ask::Tool {
            name: "run_tests".to_string(),
            input: "{}".to_string(),
        };
        vec![tests]
    }

    // The datum says what the work's change is as a round ends, once: a first version is written only where a file is
    // changed, the same text is not written again, and a change taken back is a version that says no file is changed,
    // once. Fails where the look writes a version for a work that never changed a file, writes the text the latest
    // version says, leaves the datum saying a file is changed after the change is taken back, or says that again.
    #[tokio::test]
    async fn the_datum_of_the_expected_files_is_written_where_its_text_is_another_and_a_change_taken_back_says_so() {
        let at = Expecting::start().await;
        let nothing = at.look(&Work::default(), &[], Vec::new()).await;
        assert_eq!(handed(&nothing), Vec::<&str>::new(), "{nothing:?}");
        at.change_to("2\n");
        let first = at.look(&Work::default(), SAID, Vec::new()).await;
        let [text] = handed(&first)[..] else {
            panic!("the first change is said once: {first:?}");
        };
        assert!(text.contains(VALUES) && text.ends_with("The plan says 2."), "{text}");
        // With that version kept, the same change is said by the reason that stands in the records: no version.
        let kept = keeping(&[text], Some(&first));
        let same = at.look(&kept, &[], Vec::new()).await;
        assert_eq!(handed(&same), Vec::<&str>::new(), "{same:?}");
        assert_eq!(same.expected, first.expected);
        // Correcting the reason alone writes a version. Giving that reason again writes none.
        let correction = &[(VALUES, "Example 2 specifies 2.")];
        let corrected = at.look(&kept, correction, Vec::new()).await;
        let [new_text] = handed(&corrected)[..] else {
            panic!("the new reason is said once: {corrected:?}");
        };
        assert!(
            new_text.contains(VALUES) && new_text.ends_with(correction[0].1),
            "{new_text}"
        );
        let kept = keeping(&[text, new_text], Some(&corrected));
        let repeated = at.look(&kept, correction, Vec::new()).await;
        assert_eq!(handed(&repeated), Vec::<&str>::new(), "{repeated:?}");
        assert_eq!(repeated.expected, corrected.expected);
        // The change is taken back: the datum says no file is changed.
        at.change_to("1\n");
        let none = at.none();
        let back = at.look(&kept, &[], Vec::new()).await;
        assert_eq!(handed(&back), [none.as_str()], "{back:?}");
        assert!(back.expected.is_empty() && back.found.is_empty(), "{back:?}");
        // Said, it is not said again.
        let kept = keeping(&[text, new_text, none.as_str()], Some(&back));
        let again = at.look(&kept, &[], Vec::new()).await;
        assert_eq!(handed(&again), Vec::<&str>::new(), "{again:?}");
    }

    // A return that only asks for calls writes no version of the datum, whatever the change says now, keeps the reasons
    // of the records for the change as it is, and is held to the reasons it owes as a return that hands in is. Fails
    // where such a return writes a version, is sent back for a file the records explain, or is not sent back for one
    // that nothing explains.
    #[tokio::test]
    async fn a_return_that_asks_for_calls_writes_no_version_of_the_datum_and_owes_the_reasons_the_records_lack() {
        let at = Expecting::start().await;
        at.change_to("2\n");
        let first = at.look(&Work::default(), SAID, Vec::new()).await;
        // The datum's latest version says no file is changed, the change being as the records explain it.
        let none = at.none();
        let kept = keeping(&[none.as_str()], Some(&first));
        let asked = at.look(&kept, &[], asking()).await;
        assert_eq!(handed(&asked), Vec::<&str>::new(), "{asked:?}");
        assert!(asked.found.is_empty(), "{asked:?}");
        assert_eq!(asked.expected, first.expected);
        // The same round, were it to do the cell's work, would write the version.
        let doing = at.look(&kept, &[], Vec::new()).await;
        assert_eq!(handed(&doing).len(), 1, "{doing:?}");
        // A file changed again, of which no reason stands, is owed one by the return that asks.
        at.change_to("3\n");
        let more = at.look(&Work::default(), &[], asking()).await;
        let owed = Unmet::UnexplainedExpected {
            path: VALUES.to_string(),
        };
        assert_eq!(more.found, [owed], "{more:?}");
        assert!(more.expected.is_empty(), "{more:?}");
        assert_eq!(handed(&more), Vec::<&str>::new(), "{more:?}");
    }

    /// A work whose run 7, of R2, ran its first round, its try on these at 3, and whose round ended at 4.
    fn ran_once(on: RanOn) -> Work {
        let mut work = Work::default();
        work.records.push_started(decide::Started {
            run: RunId(7),
            cell: "R2".into(),
            at: Seq(1),
            because: Vec::new(),
            basis: Default::default(),
        });
        work.records.push_rounds(Began {
            run: RunId(7),
            at: Seq(2),
        });
        work.records.push_returned(Returned {
            run: RunId(7),
            at: Seq(4),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        work.ran.push(work::Ran {
            at: Seq(3),
            run: RunId(7),
            round: 1,
            attempt: 1,
            on,
        });
        work
    }

    /// What the rounds of the fork tests ran on.
    fn sonnet() -> RanOn {
        RanOn {
            program: "claude".to_string(),
            level: "2".to_string(),
            model: "claude-sonnet-5-5".to_string(),
            effort: Some("high".to_string()),
            directory: None,
            account: None,
        }
    }

    /// This work with two rounds of another run, on the fork tests' model, whose reports of what they cost say the model's
    /// prices: three millionths of a dollar a token sent fresh and three tenths of that a token read from the cache, the
    /// first round having sent a thousand tokens and read none, the second having read a hundred thousand and sent none.
    fn with_reports(mut work: Work) -> Work {
        let report = |usd_micros, uncached_tokens, cached_tokens| Spent {
            took: Took {
                usd_micros,
                uncached_tokens,
                cache_written_tokens: Some(0),
                cached_tokens,
                ..Took::NOTHING
            },
            ..Spent::NOTHING
        };
        let run = RunId(8);
        work.sessions.push(work::Session {
            at: Seq(12),
            line: "engineer".to_string(),
            why: Why::Owner,
        });
        work.records.push_started(decide::Started {
            run,
            cell: "R2".into(),
            at: Seq(13),
            because: Vec::new(),
            basis: Default::default(),
        });
        for (round, at, spent) in [(1, 21, report(3_000, 1_000, 0)), (2, 25, report(30_000, 0, 100_000))] {
            work.records.push_rounds(Began { at: Seq(at - 1), run });
            work.ran.push(work::Ran {
                at: Seq(at),
                run,
                round,
                attempt: 1,
                on: sonnet(),
            });
            work.spent.insert((run, round), spent);
            work.measured.push(work::Measured {
                at: Seq(at + 1),
                run,
                round,
                attempt: 1,
                measures: Measures::default(),
            });
            work.records.push_returned(Returned {
                run,
                at: Seq(at + 2),
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            });
        }
        work
    }

    /// What the stand-in program of the fork tests prints for the two messages a fork is given, the first answered with a
    /// return and the second with the answer: the start, the week's usage, the first message's call, read mostly from
    /// the cache, and its result, then the question's call and its result; the first message spent $0.20 and the question $0.30, which the session's total, $0.50, is the sum of.
    const FORK_STREAM: [&str; 6] = [
        r#"{"type":"system","subtype":"init","claude_code_version":"9.9.9"}"#,
        r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","unifiedWindows":{"seven_day":{"utilization":0.67,"resetsAt":1795129200,"status":"allowed"}}}}"#,
        r#"{"type":"stream_event","event":{"type":"message_start","message":{"usage":{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":9000}}},"parent_tool_use_id":null}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"total_cost_usd":0.2,"model_usage_since_last_result":{"m":{"costUSD":0.2}},"usage":{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":9000,"output_tokens":10},"structured_output":{"outcome":{"observations":["Waiting."]}}}"#,
        r#"{"type":"stream_event","event":{"type":"message_start","message":{"usage":{"input_tokens":20,"cache_creation_input_tokens":0,"cache_read_input_tokens":9100}}},"parent_tool_use_id":null}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"total_cost_usd":0.5,"model_usage_since_last_result":{"m":{"costUSD":0.3}},"usage":{"input_tokens":20,"cache_creation_input_tokens":0,"cache_read_input_tokens":9100,"output_tokens":20},"structured_output":{"outcome":{"observations":["The task reads two ways."]}}}"#,
    ];

    /// The stand-in program of the fork tests in this directory: it keeps its arguments, where it ran and what it found
    /// there, the token, the directory and the git transports' variable it was given, its `TMPDIR` where that is a
    /// directory as it starts, and what it was sent on its input, waits while a file `hold` is in the directory, prints `stream`, and, where a file `hang` is in the
    /// directory, waits thirty seconds after it.
    fn write_program(data: &Path, stream: &[&str]) -> PathBuf {
        let program = data.join("program.sh");
        let printed: String = stream.iter().map(|line| format!("printf '%s\\n' '{line}'\n")).collect();
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{0}/args'\npwd > '{0}/cwd'\nls > '{0}/listed'\n\
             printf '%s' \"${{CLAUDE_CODE_OAUTH_TOKEN:-none}}\" > '{0}/token'\n\
             printf '%s' \"$CLAUDE_CONFIG_DIR\" > '{0}/directory'\n\
             printf '%s' \"${{HOME-unset}}\" > '{0}/home'\n\
             printf '%s' \"${{GIT_ALLOW_PROTOCOL-unset}}\" > '{0}/protocol'\ncat > '{0}/input'\n\
             if [ -d \"${{TMPDIR-}}\" ]; then printf '%s' \"$TMPDIR\" > '{0}/tmpdir'; fi\n\
             while [ -f '{0}/hold' ]; do sleep 0.02; done\n\
             if [ -f '{0}/leave' ]; then sleep 30 >/dev/null 2>&1 & echo $! > '{0}/left'; fi\n{printed}\
             if [ -f '{0}/hang' ]; then sleep 30 >/dev/null 2>&1; fi\n",
            data.display()
        );
        std::fs::write(&program, script).expect("written");
        std::fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o755)).expect("made runnable");
        program
    }

    /// The carrier a fork of work 3's first round of run 7 is asked of, its data in this directory, and that fork, of
    /// the work as [`ran_once`] keeps it: the program a stand-in ([`write_program`]) that prints [`FORK_STREAM`].
    /// The engineer's line's first session began as kept, the work's worktree is there, its project's repository
    /// beside, and the time now is ten thousand seconds in; the cache keeps a session an hour after its last call. The
    /// accounts `work` and `home` are added, and `work` is in use; no usage limit stands.
    // A program that reports no cost has its calls priced at its own table's prices, whichever program is in use: a try
    // it ran, read once another program is in use, as by an engine started again after the owner took Claude's command
    // line back into use, is priced at them, not at the table of the one in use, which holds no prices since Claude's
    // command line reports its cost. Fails where the prices are the table of the program in use. Microseconds.
    #[test]
    fn a_program_that_reports_no_cost_is_priced_at_its_own_tables_prices_whichever_is_in_use() {
        let data = tempfile::tempdir().expect("a directory");
        let mut settings =
            Settings::read(include_str!("../install.sample.toml"), &programs()).expect("the sample reads");
        let prices = crate::settings::ModelPrices {
            input: 1.25,
            cached: 0.125,
            output: 10.0,
        };
        let mut table = settings.program_named("claude").expect("claude's table").clone();
        table.prices = [("claude-sonnet-5-5".to_string(), prices)].into();
        settings.agents.programs.insert("codex".to_string(), table);
        let in_use = Programs::new(programs());
        let agents = Agents::with_clock(
            settings,
            in_use,
            data.path().to_path_buf(),
            Uuid::nil(),
            BTreeMap::new(),
            Arc::new(service::KeptTokens::new()),
            Arc::new(service::TokioClock::new(work::Time(0))),
        );
        let given = (agents.inner.given_prices(&codex::Codex)).expect("it reports no cost");
        let priced = ("codex".to_string(), "claude-sonnet-5-5".to_string());
        assert_eq!(given.get(&priced), Some(&prices.prices()));
        assert_eq!(
            agents.inner.given_prices(&claude::Claude),
            None,
            "Claude's command line reports its cost"
        );
    }

    fn forking(data: &Path) -> (Agents, git::tests::Repo, Fork) {
        let registered = programs();
        let program = write_program(data, &FORK_STREAM);
        let mut settings =
            Settings::read(include_str!("../install.sample.toml"), &registered).expect("the sample reads");
        settings
            .agents
            .programs
            .get_mut("claude")
            .expect("claude's table")
            .command = program.display().to_string();
        let repo = git::tests::Repo::new("true");
        let (agents, fork) = forking_with(data, repo.project.clone(), settings, registered);
        (agents, repo, fork)
    }

    fn forking_with(data: &Path, project: Project, settings: Settings, registered: Registry) -> (Agents, Fork) {
        let beside = repo_flows::beside();
        let declaration = declared(&beside);
        let of = Of::new(&settings, project, beside, declaration, "refs/heads/main".to_string());
        // The tokens of the accounts `work` and `home`.
        let tokens = service::KeptTokens::new();
        for (name, secret) in [("work", "sk-ant-oat01-work"), ("home", "sk-ant-oat01-home")] {
            service::Tokens::keep(&tokens, name, &Token::new(secret.to_string())).expect("kept");
        }
        let in_use = Programs::new(registered);
        let mut agents = Agents::with_clock(
            settings,
            in_use,
            data.to_path_buf(),
            Uuid::nil(),
            [("example".to_string(), Ok(of))].into(),
            Arc::new(tokens),
            Arc::new(service::TokioClock::new(work::Time(10_000_000))),
        );
        // The works' temporary directories are the test's own, not the machine's, where another test's fork of an ended
        // work of the same number would take one away.
        let temp = data.join("temp");
        std::fs::create_dir_all(&temp).expect("the temporary directory");
        Arc::get_mut(&mut agents.inner)
            .expect("the carrier is not shared yet")
            .temp = temp;
        keep_fork_session(data, WorkNumber(3));
        let place = git::place(data, &git::tag(&Uuid::nil()), WorkNumber(3));
        std::fs::create_dir_all(&place.dir).expect("the worktree");
        let first = store::First {
            title: "Greet the user".to_string(),
            level: None,
            project: Some("example".to_string()),
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        let fork = Fork {
            work: WorkNumber(3),
            reads_only: false,
            item: store::Item::new(store::ItemNumber(1), work::Time(0), first, Vec::new()),
            origin: None,
            results: Vec::new(),
            resend: None,
            tree_trial: None,
            run: RunId(7),
            round: 1,
            question: "Which words can be read two ways?".to_string(),
            into: "found".to_string(),
            ended: false,
            accounts: Default::default(),
            teller: service::ForkTeller::to_none(WorkNumber(3), Default::default()),
            cut: tokio::sync::watch::channel(false).1,
        };
        let fork = with_fork_accounts(
            fork_with_records(&agents, &fork, &fork_records()),
            default_fork_accounts(),
            None,
        );
        (agents, fork)
    }

    fn keep_fork_session(data: &Path, work: WorkNumber) {
        keep_fork_session_of(data, work, "engineer");
    }

    fn keep_fork_session_of(data: &Path, work: WorkNumber, line: &str) {
        let session = session::session(Uuid::nil(), work, line, 0);
        for (what, text) in [
            (system::Begun::System, "THE SYSTEM PROMPT"),
            (system::Begun::Form, FORK_FORM),
        ] {
            let at = system::kept_at(data, session, what);
            std::fs::create_dir_all(at.parent().expect("a directory")).expect("made");
            std::fs::write(at, text).expect("kept");
        }
    }

    fn fork_records() -> Work {
        Work {
            moments: vec![
                work::Moment {
                    from: Seq(1),
                    at: work::Time(1_000_000),
                    launch: None,
                    applied: None,
                },
                work::Moment {
                    from: Seq(5),
                    at: work::Time(6_000_000),
                    launch: None,
                    applied: None,
                },
            ]
            .into(),
            ..ran_once(sonnet())
        }
    }

    fn fork_with_records(agents: &Agents, fork: &Fork, work: &Work) -> Fork {
        fork_inputs(agents, fork, work).0
    }

    fn fork_inputs(agents: &Agents, fork: &Fork, work: &Work) -> (Fork, driver::prices::ForkPrices) {
        static OUTLINE: std::sync::OnceLock<flow::Outline> = std::sync::OnceLock::new();
        let outline = OUTLINE.get_or_init(|| flow::Outline::of(&engineer().0));
        let model_of =
            |program: &str, model: &str| crate::settings::model_id(agents.inner.programs.registered(), program, model);
        let tally = driver::history::Tally::of_outline(outline, work, &model_of);
        let origin = tally.fork_origin(work, fork.run, fork.round).map(|(origin, _)| origin);
        let prices = origin
            .as_ref()
            .and_then(|source| source.last.as_ref())
            .map(|last| tally.fork_prices(&last.on.program))
            .unwrap_or_default();
        let fork = Fork {
            origin,
            results: service::ForkResultFile::of_round(&tally, work, fork.run, fork.round),
            teller: service::ForkTeller::to_none(fork.work, prices.clone()),
            ..fork.clone()
        };
        (fork, prices)
    }

    fn default_fork_accounts() -> Vec<store::AccountRecord> {
        accounts(&[
            ("work", AccountAct::Added),
            ("home", AccountAct::Added),
            ("work", AccountAct::Taken),
        ])
    }

    /// A trial of a round whose first attempt wrote the message `old-message` on a tree with these lines, and whose
    /// second attempt wrote no message and held a later tree.
    fn isolated(data: &Path) -> (Agents, git::tests::Repo, Fork, work::Ran) {
        let (agents, repo, mut fork) = forking(data);
        let repository = &repo.project.repo;
        let file = "design/decisions/a.md";
        std::fs::create_dir_all(repository.join("design/decisions")).expect("the design directory");
        let original = [
            // Longer than one reply of the trial holds, so that it is cut after the third line and read on.
            "old-first",
            &"x".repeat(140_000),
            "old-second",
            &"y".repeat(130_000),
            "last 正文",
        ]
        .join("\n");
        let commit = git::tests::commit(repository, file, &original);
        let tree = git::tests::run(repository, &["rev-parse", &format!("{commit}:design")]);
        let earlier = std::sync::Arc::<str>::from(format!("{commit} {tree}"));
        let commit = git::tests::commit(repository, file, "the new tree has no original lines");
        let tree = git::tests::run(repository, &["rev-parse", &format!("{commit}:design")]);
        let later = std::sync::Arc::<str>::from(format!("{commit} {tree}"));
        let base = kept::base(data, fork.work, fork.run, fork.round);
        std::fs::create_dir_all(base.parent().expect("the stream directory")).expect("the stream directory is made");
        std::fs::write(
            kept::stream_at(&base, 1),
            r#"{"type":"assistant","uuid":"old-message"}"#,
        )
        .unwrap();
        std::fs::write(kept::stream_at(&base, 2), r#"{"type":"result","uuid":"later-result"}"#).unwrap();
        let mut original = fork_records().ran[0].clone();
        original.on.account = Some("home".into());
        let mut later_try = original.clone();
        later_try.at = Seq(100);
        later_try.attempt = 2;
        later_try.on.model = "different-model".into();
        fork.origin.as_mut().expect("the origin").last = Some(later_try.clone());
        fork = with_fork_accounts(fork, default_fork_accounts(), None);
        record_the_session(&agents, data, &fork);
        fork.tree_trial = Some(service::ForkTreeTrial {
            caller: WorkNumber(4),
            call: HaltId(5),
            project: "example".into(),
            tries: vec![
                driver::history::ForkTry {
                    ran: original.clone(),
                    tree: Some(earlier),
                },
                driver::history::ForkTry {
                    ran: later_try,
                    tree: Some(later),
                },
            ],
            entry_directories: vec!["decisions/".into()],
            previous: None,
        });
        (agents, repo, fork, original)
    }

    /// The session file the trial's rehearsal cuts: the round's words and the message the fork begins at.
    fn record_the_session(agents: &Agents, data: &Path, fork: &Fork) {
        let origin = fork.origin.as_ref().expect("the origin");
        let session = session::session(agents.inner.installation, fork.work, &origin.line, origin.session);
        let dir = data.join("profile/projects/a-project");
        std::fs::create_dir_all(&dir).expect("the directory of sessions");
        let record = |uuid: &str, role: &str, text: &str| {
            serde_json::json!({ "type": role, "uuid": uuid, "timestamp": "2026-01-01T00:00:00Z",
                "message": { "role": role, "content": [{ "type": "text", "text": text }] } })
        };
        let lines = [
            record("first-message", "user", "The words of the round."),
            record("old-message", "assistant", "What the round said at the cut."),
        ];
        let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        std::fs::write(dir.join(format!("{session}.jsonl")), text).expect("the session is written");
    }

    /// The part a program plays in the trial's rehearsal, run before anything else of the script: it behaves as `mode`
    /// says and reports [`VERSION`].
    fn rehearsed(data: &Path, mode: &str) -> String {
        std::fs::write(
            data.join("rehearsed.sh"),
            include_str!("../tests/all/real/rehearsed.sh"),
        )
        .expect("the rehearsal is written");
        format!(
            "if [ -n \"${{ANTHROPIC_BASE_URL:-}}\" ]; then exec sh '{}' {mode} {VERSION}; fi\n",
            data.join("rehearsed.sh").display()
        )
    }

    /// The controlled program's opening, the helpers it speaks by, and what it does after.
    fn controlled(data: &Path, tools: &str, then: &str) {
        let rehearsed = rehearsed(data, "faithful");
        let program = format!("#!/bin/sh\nset -eu\n{rehearsed}tools='{tools}'\n{CONTROLLED}{then}\n");
        std::fs::write(data.join("program.sh"), program).expect("the controlled program");
    }

    // As the command line does, the program reports how it started with every message it takes.
    const CONTROLLED: &str = r#"receive() {
    IFS= read -r frame
    printf '{"type":"system","subtype":"init","claude_code_version":"9.9.9","mcp_servers":[],"tools":%s}\n' "$tools"
    printf '%s\n' "$frame"
    printf '%s\n' '{"type":"stream_event","event":{"type":"message_start","message":{"usage":{"input_tokens":20,"cache_creation_input_tokens":0,"cache_read_input_tokens":9100}}},"parent_tool_use_id":null}'
}
result() {
    printf '{"type":"result","subtype":"success","is_error":false,"model_usage_since_last_result":{"model":{"costUSD":0.1}},"usage":{"input_tokens":20,"cache_creation_input_tokens":0,"cache_read_input_tokens":9100,"output_tokens":2},"structured_output":%s}\n' "$1"
}
"#;

    /// Runs the trial against this program and gives how it stopped, with the replies it kept.
    async fn stopped_trial(tools: &str, then: &str) -> (work::fork_tree::Stop, Vec<work::fork_tree::Reply>) {
        let data = tempfile::tempdir().expect("the carrier directory");
        let (agents, _repo, fork, _) = isolated(data.path());
        controlled(data.path(), tools, then);
        let failed = agents.inner.fork(&fork).await.expect_err("the trial stops");
        let service::ForkAttempt::Started(progress) = &failed.diagnostic.attempt else {
            panic!("the trial started: {}", failed.why);
        };
        let service::ForkEnd::Isolated(stop) = progress.end else {
            panic!("an isolated stop: {}", failed.why);
        };
        let reading = failed.diagnostic.reading.expect("the partial record is kept");
        assert!(reading.starts[0].answer_digest.is_none());
        (stop, reading.starts[0].replies.clone())
    }

    /// The version the trial's programs report, which the engine knows nothing of.
    const VERSION: &str = "9.9.9";
    const ONLY_RETURN: &str = r#"["StructuredOutput"]"#;
    const UNTIL_QUESTION: &str = "receive\nresult null\nreceive\n";
    const ASKS_A: &str = r#"result '{"tools":{"read":[{"path":"design/decisions/a.md"}]}}'"#;

    // A program that reports one more tool is never sent the question. Fails where the question goes out before the
    // start report is judged.
    #[tokio::test]
    async fn an_isolated_trial_with_an_extra_tool_never_sends_the_question() {
        let marker = tempfile::tempdir().expect("a directory");
        let marker = marker.path().join("asked");
        let then = format!(
            "receive\nresult null\nif IFS= read -r more; then : > '{}'; fi",
            marker.display()
        );
        let (stop, replies) = stopped_trial(r#"["StructuredOutput","Read"]"#, &then).await;
        assert_eq!(stop.reason, work::fork_tree::Reason::Tools);
        assert!(replies.is_empty() && !marker.exists());
    }

    // A trial runs in a directory of its own, so one of an ended work takes no turn at the place of the work's worktree
    // and takes nothing away there. Fails where it waits for that place, which the test holds. About as long as the
    // trial above that stops on the tool.
    #[tokio::test]
    async fn an_isolated_trial_of_an_ended_work_takes_no_turn_at_its_worktrees_place() {
        let data = tempfile::tempdir().expect("the carrier directory");
        let (agents, _repo, mut fork, _) = isolated(data.path());
        fork.ended = true;
        controlled(data.path(), r#"["StructuredOutput","Read"]"#, UNTIL_QUESTION);
        let _held = agents.inner.place_lock(fork.work).lock_owned().await;
        let stopped = tokio::time::timeout(std::time::Duration::from_secs(20), agents.inner.fork(&fork)).await;
        let failed = stopped
            .expect("the trial waits for no place")
            .expect_err("the trial stops");
        assert!(
            matches!(failed.diagnostic.attempt, service::ForkAttempt::Started(_)),
            "{}",
            failed.why
        );
    }

    /// A program that, in the rehearsal, does what `mode` says is refused for `refusal` before the fork's program starts,
    /// with no spend, known or unknown; the rehearsal leaves the program's directory as it was and takes its own away.
    async fn refused_in_rehearsal(mode: &str, refusal: service::RehearsalRefusal) {
        let data = tempfile::tempdir().expect("the carrier directory");
        let (agents, _repo, fork, _) = isolated(data.path());
        let marker = data.path().join("ran");
        let rehearsed = rehearsed(data.path(), mode);
        let program = format!("#!/bin/sh\n{rehearsed}: > '{}'\n", marker.display());
        std::fs::write(data.path().join("program.sh"), program).expect("the controlled program");
        let session = std::fs::read_dir(data.path().join("profile/projects/a-project"))
            .expect("the sessions")
            .next()
            .expect("the session")
            .expect("an entry")
            .path();
        let before = std::fs::read(&session).expect("the session");
        let failed = agents.inner.fork(&fork).await.expect_err("the trial is refused");
        assert_eq!(
            failed.diagnostic.attempt,
            service::ForkAttempt::NotStarted(ForkPreparation::RehearsalRefused(refusal)),
            "{}",
            failed.why
        );
        assert_eq!(failed.took, None);
        assert!(!marker.exists(), "the fork's program started");
        assert!(
            std::fs::read(&session).expect("the session") == before,
            "the session changed"
        );
        let given = std::fs::read_to_string(data.path().join("rehearsed.dirs")).expect("the directories noted");
        assert!(given.lines().all(|dir| !Path::new(dir).exists()), "{given} is left");
    }

    // A file the program's message names, sent in a request that is no call of the model. Fails where the fork starts
    // unrehearsed, or only the calls are searched.
    #[tokio::test]
    async fn an_isolated_trial_is_refused_where_the_rehearsed_program_attaches_a_file() {
        refused_in_rehearsal("attaches", service::RehearsalRefusal::Attached).await;
    }

    // The message the copy of the session holds after the cut, sent. Fails where the copy's marker is not the one
    // searched for, or is not searched for, so that a program that does not cut the session starts the fork.
    #[tokio::test]
    async fn an_isolated_trial_is_refused_where_the_rehearsed_program_sends_past_the_cut() {
        refused_in_rehearsal("after-cut", service::RehearsalRefusal::AfterCut).await;
    }

    // Calls without the session's history. Fails where the calls are not held to the history of the copy.
    #[tokio::test]
    async fn an_isolated_trial_is_refused_where_the_rehearsed_program_drops_the_history() {
        refused_in_rehearsal("forgets", service::RehearsalRefusal::History).await;
    }

    // A request that cannot be searched, beside faithful calls. Fails where the fork starts although the stand-in noted
    // that it could not read a request.
    #[tokio::test]
    async fn an_isolated_trial_is_refused_where_a_rehearsed_request_cannot_be_searched() {
        refused_in_rehearsal("encodes", service::RehearsalRefusal::Tools).await;
    }

    // The fork's program is held to the version its rehearsal reported. Fails where the real start's version is taken
    // as it comes.
    #[tokio::test]
    async fn an_isolated_trial_stops_where_the_version_changes_after_the_rehearsal() {
        let changed = CONTROLLED.replace(VERSION, "9.9.10");
        let data = tempfile::tempdir().expect("the carrier directory");
        let (agents, _repo, fork, _) = isolated(data.path());
        let rehearsed = rehearsed(data.path(), "faithful");
        let program = format!("#!/bin/sh\nset -eu\n{rehearsed}tools='{ONLY_RETURN}'\n{changed}receive\n");
        std::fs::write(data.path().join("program.sh"), program).expect("the controlled program");
        let failed = agents.inner.fork(&fork).await.expect_err("the trial stops");
        let service::ForkAttempt::Started(progress) = &failed.diagnostic.attempt else {
            panic!("the trial started: {}", failed.why);
        };
        assert!(
            matches!(
                progress.end,
                service::ForkEnd::Isolated(work::fork_tree::Stop {
                    reason: work::fork_tree::Reason::Version,
                    ..
                })
            ),
            "{:?}",
            progress.end
        );
    }

    // No fixed time bounds the model's turn (principle judged-by-own-history): once the program has the question, the
    // clock is moved past any such bound before the program answers. Git runs before that, on the real clock.
    #[tokio::test]
    async fn an_isolated_trial_waits_out_a_turn_however_long_it_takes() {
        let data = tempfile::tempdir().expect("the carrier directory");
        let (agents, _repo, fork, _) = isolated(data.path());
        let asked = data.path().join("asked");
        let go = data.path().join("go");
        let then = format!(
            "{UNTIL_QUESTION}: > '{}'\nwhile [ ! -e '{}' ]; do sleep 0.01; done\nresult '{{\"outcome\":{{\"dealt_with\":[],\"outputs\":{{\"found\":\"late\"}}}}}}'",
            asked.display(),
            go.display()
        );
        controlled(data.path(), ONLY_RETURN, &then);
        let pass_time = async {
            while !asked.exists() {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
            tokio::time::pause();
            tokio::time::advance(std::time::Duration::from_secs(3600)).await;
            tokio::time::resume();
            std::fs::write(&go, "").expect("the program is let go on");
            std::future::pending::<()>().await
        };
        let forked = tokio::select! {
            forked = agents.inner.fork(&fork) => forked.expect("the slow answer is taken"),
            () = pass_time => unreachable!("the wait does not end"),
        };
        assert!(forked.answer.is_some_and(|answer| answer.contains("late")));
    }

    // With no time bound on a turn, a program that neither writes nor ends is ended by the withdrawal alone. The fork
    // returns only once its program has ended, so a signal that does not reach the program leaves it running and fails.
    #[tokio::test]
    async fn an_isolated_trial_of_a_silent_program_ends_when_its_request_is_given_up() {
        let data = tempfile::tempdir().expect("the carrier directory");
        let (agents, _repo, fork, _) = isolated(data.path());
        let asked = data.path().join("asked");
        let then = format!("{UNTIL_QUESTION}: > '{}'\nexec sleep 600", asked.display());
        controlled(data.path(), ONLY_RETURN, &then);
        let (cut_by, cut) = tokio::sync::watch::channel(false);
        let fork = Fork { cut, ..fork };
        let give_up = async {
            while !asked.exists() {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
            cut_by.send(true).expect("the fork listens");
            std::future::pending::<()>().await
        };
        let ended = async {
            tokio::select! {
                forked = agents.inner.fork(&fork) => forked,
                () = give_up => unreachable!("the wait does not end"),
            }
        };
        let failed = tokio::time::timeout(std::time::Duration::from_secs(10), ended)
            .await
            .expect("the trial ends")
            .expect_err("the trial is stopped");
        let service::ForkAttempt::Started(progress) = &failed.diagnostic.attempt else {
            panic!("the trial started: {}", failed.why);
        };
        let service::ForkEnd::Isolated(stop) = progress.end else {
            panic!("an isolated stop: {}", failed.why);
        };
        assert_eq!(stop.reason, work::fork_tree::Reason::Stopped);
        assert_eq!(failed.took.expect("the cost is recorded").usd_micros, 100_000);
    }

    #[tokio::test]
    async fn an_isolated_trial_stops_on_an_acknowledgement_of_other_text() {
        let then = format!(
            "{UNTIL_QUESTION}{ASKS_A}\nIFS= read -r frame\nprintf '%s\\n' \"$frame\" | sed 's/old-first/old-fist/'\nresult '{{\"outcome\":{{\"outputs\":{{\"found\":\"x\"}}}}}}'"
        );
        let (stop, replies) = stopped_trial(ONLY_RETURN, &then).await;
        assert_eq!(stop.reason, work::fork_tree::Reason::Receipt);
        assert_eq!(replies.len(), 1);
        assert!(replies[0].written && !replies[0].acknowledged);
    }

    #[tokio::test]
    async fn an_isolated_reply_the_program_does_not_take_is_not_recorded_as_written() {
        let then = format!("{UNTIL_QUESTION}exec 0<&-\n{ASKS_A}\nsleep 5");
        let (stop, replies) = stopped_trial(ONLY_RETURN, &then).await;
        assert_eq!(stop.reason, work::fork_tree::Reason::Input);
        assert_eq!(replies.len(), 1);
        assert!(!replies[0].written && !replies[0].acknowledged);
    }

    #[tokio::test]
    async fn an_isolated_trial_stops_a_range_asked_again_and_again() {
        let then = format!("{UNTIL_QUESTION}while :; do\n{ASKS_A}\nreceive\ndone");
        let (stop, replies) = stopped_trial(ONLY_RETURN, &then).await;
        assert_eq!(stop.reason, work::fork_tree::Reason::Repeated);
        assert_eq!(replies.len(), 2);
    }

    #[tokio::test]
    async fn an_isolated_trial_stops_at_its_limit_of_replies() {
        let then = format!(
            "{UNTIL_QUESTION}i=1\nwhile :; do\nresult \"{{\\\"tools\\\":{{\\\"read\\\":[{{\\\"path\\\":\\\"elsewhere.md\\\",\\\"from\\\":$i}}]}}}}\"\nreceive\ni=$((i+1))\ndone"
        );
        let (stop, replies) = stopped_trial(ONLY_RETURN, &then).await;
        assert_eq!(stop.reason, work::fork_tree::Reason::Limit);
        assert_eq!(replies.len(), 24);
    }

    // A later attempt whose stream is gone or empty does not show that it wrote no message, so the trial is refused:
    // falling back to the earlier attempt would give its tree as the original one.
    #[tokio::test]
    async fn an_isolated_trial_does_not_fall_back_past_a_missing_or_empty_later_stream() {
        let data = tempfile::tempdir().expect("the carrier directory");
        let (agents, _repo, fork, _) = isolated(data.path());
        let marker = data.path().join("ran");
        controlled(data.path(), ONLY_RETURN, &format!(": > '{}'", marker.display()));
        let later = kept::stream_at(&kept::base(data.path(), fork.work, fork.run, fork.round), 2);
        for empty in [true, false] {
            if empty {
                std::fs::write(&later, "").unwrap();
            } else {
                std::fs::remove_file(&later).unwrap();
            }
            let failed = agents
                .inner
                .fork(&fork)
                .await
                .expect_err("the source cannot be verified");
            assert!(
                failed.took.is_none() && failed.diagnostic.reading.is_none(),
                "{}",
                failed.why
            );
        }
        assert!(!marker.exists(), "no program started");
    }

    #[tokio::test]
    async fn an_isolated_fork_discovers_reads_and_recovers_the_historical_answer() {
        let data = tempfile::tempdir().expect("the carrier directory");
        let data = data.path();
        let (agents, _repo, fork, original) = isolated(data);
        let program = r#"#!/bin/sh
set -eu
[ "${CLAUDE_CODE_DISABLE_FILE_MENTIONS}" = 1 ]
[ -z "$(ls -A)" ]
model=
message=
while [ "$#" -gt 0 ]; do
    case "$1" in
        --model) shift; model="$1" ;;
        --resume-session-at) shift; message="$1" ;;
    esac
    shift
done
[ "$model" != different-model ]
[ "$message" = old-message ]
receive() {
    IFS= read -r frame
    printf '%s\n' '{"type":"system","subtype":"init","claude_code_version":"9.9.9","mcp_servers":[],"tools":["StructuredOutput"]}'
    printf '%s\n' "$frame"
    printf '%s\n' '{"type":"stream_event","event":{"type":"message_start","message":{"usage":{"input_tokens":20,"cache_creation_input_tokens":0,"cache_read_input_tokens":9100}}},"parent_tool_use_id":null}'
}
result() {
    printf '{"type":"result","subtype":"success","is_error":false,"model_usage_since_last_result":{"model":{"costUSD":0.1}},"usage":{"input_tokens":20,"cache_creation_input_tokens":0,"cache_read_input_tokens":9100,"output_tokens":2},"structured_output":%s}\n' "$1"
}
receive
result null
receive
case "$frame" in *old-first*|*old-second*) exit 2 ;; esac
result '{"tools":{"read":[{"path":"design/decisions/"}]}}'
receive
case "$frame" in *design/decisions/a.md*) ;; *) exit 3 ;; esac
case "$frame" in *old-first*|*old-second*) exit 4 ;; esac
if [ "$CLAUDE_CODE_OAUTH_TOKEN" = 'sk-ant-oat01-home' ]; then
    printf '%s\n' '{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1795129200,"rateLimitType":"seven_day"}}'
    printf '%s\n' '{"type":"result","subtype":"success","is_error":true,"api_error":"usage_limit_reached","result":"You have hit your weekly limit","model_usage_since_last_result":{"model":{"costUSD":0.1}},"usage":{"input_tokens":20,"cache_creation_input_tokens":0,"cache_read_input_tokens":9100,"output_tokens":2}}'
    exit 1
fi
result '{"tools":{"read":[{"path":"design/decisions/a.md"},{"path":"outside.md"}]}}'
receive
case "$frame" in *old-first*old-second*'cut · next 4'*) ;; *) exit 5 ;; esac
case "$frame" in *'last 正文'*|*outside.md*) exit 6 ;; esac
result '{"tools":{"read":[{"path":"design/decisions/a.md","from":4}]}}'
receive
case "$frame" in *'last 正文'*end*) ;; *) exit 7 ;; esac
case "$frame" in *'the new tree'*) exit 8 ;; esac
result '{"outcome":{"outputs":{"found":"I read the original."}}}'
"#;
        let program = program.replacen("set -eu\n", &format!("set -eu\n{}", rehearsed(data, "faithful")), 1);
        std::fs::write(data.join("program.sh"), program).expect("the controlled program");
        let result = agents.inner.fork(&fork).await.expect("the controlled fork answered");
        let reading = result.diagnostic.reading.expect("reading evidence");
        assert_eq!(reading.attempt, 1);
        assert_eq!(reading.model, original.on.model);
        assert_eq!(reading.project, "example");
        assert_eq!(result.account, "work");
        assert_eq!(result.instead, Some(driver::Instead::AtLimit("home".into())));
        let [limited, start] = reading.starts.as_slice() else {
            panic!("the account at its limit and the fallback each started once");
        };
        assert_eq!((limited.number, start.number), (1, 2));
        assert_eq!(limited.ended, work::fork_tree::End::Interrupted);
        assert_eq!(limited.replies.len(), 1);
        assert!(limited.replies[0].acknowledged);
        assert_eq!(start.ended, work::fork_tree::End::Answered);
        assert!(
            start
                .replies
                .iter()
                .all(|r| r.written && r.acknowledged && r.model_called)
        );
        assert_eq!(
            (start.replies[1].parts[0].last, start.replies[1].parts[0].next),
            (Some(3), Some(4))
        );
        assert_eq!(start.replies[1].parts[1].path, None);
        assert_eq!(result.took.usd_micros, 800_000);

        let recorded = serde_json::to_string(&reading).unwrap();
        assert!(recorded.contains("design/decisions/a.md"), "{recorded}");
        for hidden in ["old-first", "old-second", "outside.md", "I read the original."] {
            assert!(!recorded.contains(hidden), "{hidden}: {recorded}");
        }
        std::fs::remove_file(&result.kept).expect("simulate an answer file that did not survive restart");
        let mut left = fork_left_from(&fork, reading.fork, Default::default());
        let mut beginning = reading.clone();
        beginning.starts.truncate(1);
        beginning.starts[0].replies.clear();
        left.reading = Some(Box::new(beginning));
        let base = kept::base(data, fork.work, fork.run, fork.round);
        let journal = tree_trial::trial_file(&base, reading.fork, 2, "json");
        let mut before_terminal = reading.clone();
        before_terminal.starts.remove(0);
        before_terminal.starts[0].ended = work::fork_tree::End::Interrupted;
        before_terminal.starts[0].answer_digest = None;
        std::fs::write(&journal, serde_json::to_vec(&before_terminal).unwrap()).unwrap();
        let recovered = agents
            .inner
            .recover_tree_trial(&left)
            .await
            .expect("the trial is found");
        assert_eq!(recovered.took, result.took);
        let recovered = recovered.reading.expect("reading evidence");
        assert_eq!(recovered, reading);
        assert_eq!(
            agents.inner.saved_trial_answer(&recovered).await.unwrap(),
            result.answer.unwrap()
        );
        std::fs::write(&result.kept, r#"{"outcome":{"outputs":{"found":"Another answer"}}}"#).unwrap();
        assert!(agents.inner.saved_trial_answer(&recovered).await.is_err());
        std::fs::remove_file(&result.kept).unwrap();
        let mut other_call = recovered;
        other_call.call = HaltId(6);
        assert!(agents.inner.saved_trial_answer(&other_call).await.is_err());

        use work::fork_tree::{End, Reason, Stage, Stop as TrialStop};
        for (ended, stop) in [
            (
                End::Refused,
                TrialStop {
                    stage: Stage::Final,
                    reason: Reason::Limit,
                },
            ),
            (
                End::Indeterminate,
                TrialStop {
                    stage: Stage::Evidence,
                    reason: Reason::Evidence,
                },
            ),
        ] {
            let start = &mut before_terminal.starts[0];
            start.ended = ended;
            start.stop = Some(stop);
            std::fs::write(&journal, serde_json::to_vec(&before_terminal).unwrap()).unwrap();
            let stopped = agents.inner.recover_tree_trial(&left).await.unwrap();
            assert_eq!(stopped.took, result.took);
            let stopped = stopped.reading.unwrap();
            assert_eq!((stopped.starts[1].ended, stopped.starts[1].stop), (ended, Some(stop)));
            assert!(agents.inner.saved_trial_answer(&reading).await.is_err());
        }

        std::fs::remove_file(journal).expect("simulate a lost exchange journal");
        let damaged = agents.inner.recover_tree_trial(&left).await.unwrap();
        assert_eq!(damaged.took, result.took);
        let damaged = damaged.reading.unwrap();
        assert_eq!(damaged.call, reading.call);
        assert_eq!(damaged.starts[1].ended, work::fork_tree::End::Indeterminate);
        assert!(agents.inner.saved_trial_answer(&damaged).await.is_err());

        // With no stream left to tell it, what the trial cost is kept as not known.
        for start in 1..=2 {
            std::fs::write(tree_trial::trial_file(&base, reading.fork, start, "stream.jsonl"), "").unwrap();
        }
        let untold = agents
            .inner
            .recover_tree_trial(&left)
            .await
            .expect("the trial is found");
        assert_eq!(untold.took, Took::not_known());
    }

    fn with_fork_accounts(mut fork: Fork, records: Vec<store::AccountRecord>, resets: Option<work::Time>) -> Fork {
        let original = fork.origin.as_ref().and_then(|origin| origin.last.as_ref());
        fork.accounts = driver::Accounts::new(records, &["claude", "codex"]).for_session(
            original.map_or("claude", |last| last.on.program.as_str()),
            original.and_then(|last| last.on.account.as_deref()),
            fork.item.account.as_ref().map(|pin| pin.account.as_str()),
            |_| resets,
        );
        fork
    }

    fn fork_left_from(fork: &Fork, n: usize, prices: driver::prices::ForkPrices) -> ForkLeft {
        ForkLeft {
            reading: None,
            work: fork.work,
            program: fork
                .origin
                .as_ref()
                .and_then(|origin| origin.last.as_ref())
                .map(|last| last.on.program.clone()),
            prices,
            run: fork.run,
            round: fork.round,
            n,
            next_file: None,
        }
    }

    /// The form of return a forked session began with: the blocks `found` and `notes` hold a text, `verdict` is a choice,
    /// `questions` a list.
    const FORK_FORM: &str = concat!(
        r#"{"type":"object","properties":{"outcome":{"type":"object","properties":{"outputs":{"type":"object","#,
        r#""properties":{"found":{"type":"string"},"notes":{"type":"string"},"verdict":{"type":"object","#,
        r#""properties":{"value":{"type":"string","enum":["yes","no"]},"why":{"type":"string"}}},"#,
        r#""questions":{"type":"array","items":{"type":"string"}}}}}}}}"#
    );

    /// A result of `query` too long for a message, which a message gives cut, its whole in a file.
    fn long_query_result() -> String {
        format!("{{\"rows\": [{}{{\"n\": 1}}]}}", "{\"n\": 1},".repeat(2_000))
    }

    /// A request of the tool `query`.
    fn query_asked() -> work::Halt {
        work::Halt::Asked(work::Ask::Tool {
            name: tools::QUERY.to_string(),
            input: "{\"sql\": \"SELECT 1\"}".to_string(),
        })
    }

    // A round is given the results of the calls its run's rounds are given, and the file of each it is given cut is
    // written for it alone: of a work each of whose runs was given a result cut, making the latest run's round ready
    // writes that round's one file, as many after twenty runs as after ten. Fails where the files of every cut result
    // the work had are written again for each round, or none is written.
    #[tokio::test]
    async fn a_round_made_ready_writes_the_files_of_its_own_cut_results_alone() {
        let (flow, beside) = engineer();
        for runs in [10, 20] {
            let dir = tempfile::tempdir().expect("a directory");
            let files = dir.path().join("files");
            let mut work = Work::default();
            for r in 1..=runs {
                let call = HaltId(r);
                work.halts.insert(call, query_asked());
                work.results.insert(call, long_query_result().into());
                work.given.insert((RunId(r), 1), work::Given::Results(vec![call]));
            }
            let needs = context::needs(&flow, &work, RunId(runs), 1, &BTreeSet::new());
            let given = calls_given(&flow, &beside, &work, &needs, &files)
                .await
                .expect("the results are given");
            assert_eq!(
                given.keys().copied().collect::<Vec<_>>(),
                [HaltId(runs)],
                "after {runs} runs"
            );
            let written: Vec<String> = (std::fs::read_dir(&files).expect("the files"))
                .map(|entry| entry.expect("an entry").file_name().to_string_lossy().to_string())
                .collect();
            assert_eq!(written, [format!("{runs}.txt")], "the files written after {runs} runs");
        }
    }

    // A fork of an old round is given that round's results again, so the file of each the round was given cut is
    // written for the fork, from what the work holds, and the file of a call the round was not given is not. Fails
    // where a fork names a file the sweep took away, or writes the files of the work's other calls.
    #[tokio::test]
    async fn a_fork_writes_the_files_of_its_rounds_cut_results() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, mut fork) = forking(&data);
        let temp = data.join("temp");
        let [first, repeated, failed, target, other] = [70_703, 70_701, 70_704, 70_702, 70_705].map(HaltId);
        let mut kept = fork_records();
        let on = kept.ran[0].on.clone();
        kept.back.insert((fork.run, 1), Back::HandedIn(Vec::new()).into());
        for (round, at, ended) in [(2, 6, decide::Ending::Failed), (3, 9, decide::Ending::CameBack)] {
            kept.records.push_rounds(Began {
                run: fork.run,
                at: Seq(at),
            });
            kept.ran.push(work::Ran {
                run: fork.run,
                round,
                attempt: 1,
                at: Seq(at + 1),
                on: on.clone(),
            });
            kept.records.push_returned(Returned {
                run: fork.run,
                at: Seq(at + 2),
                ended,
                calls_line: None,
                failed: None,
            });
        }
        kept.back.insert(
            (fork.run, 2),
            Arc::new(Back::Failed {
                why: "The earlier round failed.".to_string(),
                failure: Failure::Passing,
                resets: None,
                hindrance: None,
                outside: Vec::new(),
            }),
        );
        for (round, calls) in [
            (1, vec![first, repeated]),
            (2, vec![failed]),
            (3, vec![target, repeated]),
        ] {
            kept.given.insert((fork.run, round), work::Given::Results(calls));
        }
        // The first is a call of `run_tests` whose result a datum holds, the records keeping its place there.
        let held = format!("Call 1. It gave:\n{}", long_query_result());
        let gave = work::Gave::Within {
            block: "test_runs".into(),
            at: Seq(1),
            from: held.len() - long_query_result().len(),
            len: long_query_result().len(),
        };
        kept.contents.insert(("test_runs".into(), Seq(1)), held.into());
        for call in [first, repeated, failed, target, other] {
            let (asked, result) = match call == first {
                true => (
                    work::Halt::Asked(work::Ask::Tool {
                        name: tools::RUN_TESTS.to_string(),
                        input: "{}".to_string(),
                    }),
                    gave.kept(),
                ),
                false => (query_asked(), long_query_result()),
            };
            kept.halts.insert(call, asked);
            kept.results.insert(call, result.into());
        }
        fork.round = 3;
        fork = fork_with_records(&agents, &fork, &with_reports(kept));
        assert_eq!(
            fork.results.iter().map(|result| result.call).collect::<Vec<_>>(),
            [first, repeated, target]
        );
        let files = tools::files_dir(&temp, &git::tag(&Uuid::nil()), fork.work);
        let file = |call: HaltId| files.join(format!("{}.txt", call.0));
        let before = decide::entries_read();
        agents.inner.fork(&fork).await.expect("the fork is asked");
        assert_eq!(
            decide::entries_read(),
            before,
            "a fully priced reply needs no earlier reports"
        );
        for call in [first, repeated, target] {
            assert_eq!(
                std::fs::read_to_string(file(call)).expect("the cut result"),
                long_query_result()
            );
        }
        assert!(!file(failed).exists(), "the call given only to the failed round");
        assert!(!file(other).exists(), "the call never given");
    }

    // A fork writes its answer in a block of the form its session had that holds a text: one that is a choice, a list, or
    // no block of the form at all is refused before any program runs, naming the blocks that hold a text; a form that
    // cannot be read has none. Fails where a name is taken as it is given.
    #[tokio::test]
    async fn a_fork_asked_to_write_in_a_block_that_holds_no_text_is_refused_naming_the_blocks_that_do() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        for into in ["verdict", "questions", "plan_owner", ""] {
            let asked = Fork {
                into: into.to_string(),
                ..fork.clone()
            };
            let refused = agents.inner.fork(&asked).await.expect_err("refused");
            assert!(
                matches!(
                    &refused.diagnostic.attempt,
                    ForkAttempt::NotStarted(ForkPreparation::InvalidDestination { blocks })
                        if blocks.iter().any(|block| block == "found") && blocks.iter().any(|block| block == "notes")
                ),
                "{:?}",
                refused.diagnostic.attempt
            );
            assert!(
                refused.why.contains(&format!("`{into}` is no block"))
                    && refused.why.contains("`found`")
                    && refused.why.contains("`notes`")
                    && !refused.why.contains("`verdict`,")
                    && !refused.why.contains("`questions`."),
                "{into}: {}",
                refused.why
            );
            assert!(!data.join("args").exists(), "no program ran for {into}");
        }
        assert_eq!(text_blocks(FORK_FORM), ["found", "notes"]);
        assert!(text_blocks("not a form").is_empty());
        assert!(text_blocks("{\"type\":\"object\"}").is_empty());
    }

    /// The records of what was done to the accounts, in order, a millisecond apart.
    fn accounts(done: &[(&str, store::AccountAct)]) -> Vec<store::AccountRecord> {
        (1..)
            .zip(done)
            .map(|(at, (name, what))| store::AccountRecord {
                name: name.to_string(),
                what: *what,
                kind: (*what == store::AccountAct::Added).then_some(store::AccountKind::Token),
                program: (*what == store::AccountAct::Added).then(|| "claude".to_string()),
                at: work::Time(at),
                taker: store::AccountTaker::Owner,
                left_resets: None,
                left_ceiling: None,
            })
            .collect()
    }

    // A fork runs under the account its session's last try ran under, whose cache holds the session, given its token
    // and the engine's directory; where that account was removed, the try ran under none, or that account is at its
    // usage limit until a time to come, under the account in use, and it says why; with none in use, such a fork runs
    // nothing and fails, saying none is; where the account in use was added for another program than the one that made
    // the session, it fails, saying which. What its
    // stream says of the usage of the account it ran under comes with it; it is given the variable the flows give every
    // agent's program, as a round is. Five forks of a stand-in program: a few tens of milliseconds.
    #[tokio::test(start_paused = true)]
    async fn a_fork_runs_under_its_sessions_account_or_the_one_in_use_saying_why_and_none_with_none_in_use() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let given = || std::fs::read_to_string(data.join("token")).expect("what it was given");
        // The session's try ran under no account: under the one in use.
        let forked = agents.inner.fork(&fork).await.expect("the fork is asked");
        assert_eq!(
            (forked.account.as_str(), forked.instead, given()),
            ("work", Some(Instead::NoAccount), "sk-ant-oat01-work".to_string())
        );
        let profile = std::fs::read_to_string(data.join("directory")).expect("its directory");
        assert_eq!(profile, data.join("profile").display().to_string());
        // Under the engine's own home, never the owner's: where the owner's login of `gh` is not.
        assert_eq!(
            std::fs::read_to_string(data.join("home")).expect("its home"),
            data.join("home").display().to_string()
        );
        // Its `TMPDIR` is the work's own directory, there as it starts.
        let own = tools::work_dir(&data.join("temp"), &git::tag(&Uuid::nil()), fork.work);
        assert_eq!(
            std::fs::read_to_string(data.join("tmpdir")).expect("its `TMPDIR`, a directory as it started"),
            own.display().to_string()
        );
        // It is given the variable the flows give every agent's program, which has git refuse every transport.
        assert_eq!(
            std::fs::read_to_string(data.join("protocol")).expect("what it was given"),
            "none"
        );
        assert_eq!(
            forked.usage.into_iter().map(|(_, said)| said).collect::<Vec<_>>(),
            [driver::Said::Windows(vec![driver::Window {
                name: "seven_day".to_string(),
                utilization: Some(0.67),
                resets: Some(work::Time(1_795_129_200_000)),
                allowed: true,
                length: Some(604_800_000),
                lapses: true,
                refused: false,
            }])]
        );
        let mut kept = fork_records();
        kept.ran[0].on.account = Some("home".to_string());
        let under_home = fork_with_records(&agents, &fork, &kept);
        let under = |done: &[(&str, AccountAct)]| with_fork_accounts(under_home.clone(), accounts(done), None);
        let mut done = vec![
            ("work", AccountAct::Added),
            ("home", AccountAct::Added),
            ("work", AccountAct::Taken),
        ];
        let forked = agents.inner.fork(&under(&done)).await.expect("the fork is asked");
        assert_eq!(
            (forked.account.as_str(), forked.instead, given()),
            ("home", None, "sk-ant-oat01-home".to_string())
        );
        // The session's account is at its usage limit, which resets after now, ten thousand seconds in: under the one
        // in use. Once the limit has reset, under the session's own again.
        let limited = |resets| with_fork_accounts(under_home.clone(), accounts(&done), Some(work::Time(resets)));
        let forked = agents
            .inner
            .fork(&limited(20_000_000))
            .await
            .expect("the fork is asked");
        assert_eq!(
            (forked.account.as_str(), forked.instead, given()),
            (
                "work",
                Some(Instead::AtLimit("home".to_string())),
                "sk-ant-oat01-work".to_string()
            )
        );
        // An item pinned to another account since: the fork runs under the pin with no reason said for it, and the
        // preview does not say that account's cache holds the session.
        let mut moved = under_home.clone();
        moved.item.account = Some(store::Pin {
            account: "work".to_string(),
            program: "claude".to_string(),
        });
        let moved = with_fork_accounts(moved, accounts(&done), None);
        let previewed = (agents.inner.preview(&moved, &Default::default()).await).expect("previewed");
        assert_eq!(previewed.cache, PreviewCache::Pinned("home".to_string()));
        let forked = agents.inner.fork(&moved).await.expect("the fork is asked");
        assert_eq!((forked.account.as_str(), forked.instead), ("work", None));
        // A preview says that the fork would leave the session's account, whose cache holds it.
        let previewed = (agents.inner.preview(&limited(20_000_000), &Default::default()).await).expect("previewed");
        assert_eq!(previewed.cache, PreviewCache::AtLimit("home".to_string()));
        let resets = agents.inner.clock.now().expect("the clock").0 + 1000;
        let queued = limited(resets);
        let line = &queued.origin.as_ref().expect("the origin").line;
        let turn = agents.inner.fork_lock(queued.work, line).lock_owned().await;
        let asked = agents.inner.fork(&queued);
        tokio::pin!(asked);
        tokio::select! {
            biased;
            _ = &mut asked => panic!("the fork starts before its turn"),
            () = tokio::time::advance(std::time::Duration::from_secs(1)) => {}
        }
        drop(turn);
        let forked = asked.await.expect("the fork is asked");
        assert_eq!(
            (forked.account.as_str(), forked.instead, given()),
            ("home", None, "sk-ant-oat01-home".to_string())
        );
        done.push(("home", AccountAct::Removed));
        let previewed = (agents.inner.preview(&under(&done), &Default::default()).await).expect("previewed");
        assert_eq!(previewed.cache, PreviewCache::Removed("home".to_string()));
        let forked = agents.inner.fork(&under(&done)).await.expect("the fork is asked");
        assert_eq!(
            (forked.account.as_str(), forked.instead, given()),
            (
                "work",
                Some(Instead::Removed("home".to_string())),
                "sk-ant-oat01-work".to_string()
            )
        );
        // With none in use, a session last run under none has no account to run under.
        std::fs::remove_file(data.join("token")).expect("taken away");
        let none = with_fork_accounts(fork.clone(), accounts(&[("work", AccountAct::Added)]), None);
        let refused = agents.inner.fork(&none).await.expect_err("no account is in use");
        assert_eq!(refused.why, "No account is in use: choose one on the Settings view.");
        assert_eq!(refused.took, None, "nothing was run, and nothing cost");
        assert!(!data.join("token").exists(), "nothing was run");
        let previewed = agents.inner.preview(&none, &Default::default()).await;
        assert_eq!(previewed.expect_err("no account is in use"), refused);
        // The account in use, with the session's last try under none, was added for another program than the one that
        // made the session, which can neither read it nor go on in it: the fork is refused, saying which.
        let mut elsewhere = accounts(&[("home", AccountAct::Added), ("home", AccountAct::Taken)]);
        elsewhere[0].program = Some("codex".to_string());
        let other = with_fork_accounts(fork.clone(), elsewhere, None);
        let refused = agents
            .inner
            .fork(&other)
            .await
            .expect_err("the account in use is of another program");
        assert!(
            refused.why.contains("was added for codex"),
            "the program that made the session is not the account's: {}",
            refused.why
        );
        assert!(
            !data.join("token").exists(),
            "nothing was run under the account of another program"
        );
        // The session's account was removed and the account in use was added for another program: the fork is refused
        // for that, and no token of the account in use is given to the program that made the session.
        let mut removed = accounts(&[
            ("home", AccountAct::Added),
            ("gpt", AccountAct::Added),
            ("gpt", AccountAct::Taken),
            ("home", AccountAct::Removed),
        ]);
        removed[1].program = Some("codex".to_string());
        let gone = with_fork_accounts(under_home, removed.clone(), None);
        let refused = agents
            .inner
            .fork(&gone)
            .await
            .expect_err("the session's account was removed and the one in use is of another program");
        assert!(
            refused.why.contains("was added for codex"),
            "the program that made the session is not the account's: {}",
            refused.why
        );
        assert!(
            refused.why.contains("`home`, was removed"),
            "the removed account of the session is said: {}",
            refused.why
        );
        assert_eq!(
            refused.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::OtherProgramSession)
        );
        assert_eq!(refused.took, None, "nothing was run, and nothing cost");
        assert!(
            !data.join("token").exists(),
            "nothing was run under the account of another program"
        );
        // An item pinned to an account that was removed: the fork says that, not that no account is in use, while one is.
        let mut pinned = gone.clone();
        pinned.item.account = Some(store::Pin {
            account: "home".to_string(),
            program: "claude".to_string(),
        });
        let pinned = with_fork_accounts(pinned, removed, None);
        let refused = agents
            .inner
            .fork(&pinned)
            .await
            .expect_err("the account the item is pinned to was removed");
        assert!(
            refused.why.contains("pinned to the account `home`, which was removed"),
            "the removed pin is said: {}",
            refused.why
        );
        assert_eq!(
            refused.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::PinnedAccountRemoved)
        );
        assert_eq!(refused.took, None, "nothing was run, and nothing cost");
        assert!(!data.join("token").exists(), "nothing was run");
    }

    // A fork that meets the usage limit of its session's account, which no limit standing told of, is asked once more
    // under the account in use, saying so, what both cost counted; where the session's account is the one in use, it
    // is asked no more, and fails. Three forks of a stand-in program that refuses one token as at its weekly limit: a
    // few tens of milliseconds.
    #[tokio::test]
    async fn a_fork_that_meets_its_sessions_account_at_its_limit_is_asked_once_more_under_the_one_in_use() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let limit = [
            r#"{"type":"system","subtype":"init","claude_code_version":"9.9.9"}"#,
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1795129200,"rateLimitType":"seven_day"}}"#,
            r#"{"type":"result","subtype":"success","is_error":true,"api_error":"usage_limit_reached","result":"You have hit your weekly limit","total_cost_usd":0}"#,
        ];
        let printed =
            |stream: &[&str]| -> String { stream.iter().map(|line| format!("printf '%s\\n' '{line}'\n")).collect() };
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$CLAUDE_CODE_OAUTH_TOKEN\" >> '{0}/tokens'\ncat > /dev/null\n\
             if [ \"$CLAUDE_CODE_OAUTH_TOKEN\" = 'sk-ant-oat01-home' ]; then\n{1}exit 1\nfi\n{2}",
            data.display(),
            printed(&limit),
            printed(&FORK_STREAM),
        );
        std::fs::write(data.join("program.sh"), script).expect("written");
        let tokens = || {
            let given = std::fs::read_to_string(data.join("tokens")).unwrap_or_default();
            std::fs::remove_file(data.join("tokens")).expect("taken away");
            given.lines().map(str::to_string).collect::<Vec<_>>()
        };
        let mut kept = fork_records();
        kept.ran[0].on.account = Some("home".to_string());
        let under = |done: &[(&str, AccountAct)]| {
            with_fork_accounts(fork_with_records(&agents, &fork, &kept), accounts(done), None)
        };
        let work_in_use = [
            ("work", AccountAct::Added),
            ("home", AccountAct::Added),
            ("work", AccountAct::Taken),
        ];
        let forked = agents.inner.fork(&under(&work_in_use)).await.expect("asked again");
        assert_eq!(tokens(), ["sk-ant-oat01-home", "sk-ant-oat01-work"]);
        assert_eq!(
            (forked.account.as_str(), forked.instead),
            ("work", Some(Instead::AtLimit("home".to_string())))
        );
        assert_eq!(forked.took.usd_micros, 500_000, "the refused one cost nothing");
        let answer: serde_json::Value =
            serde_json::from_str(forked.answer.as_deref().expect("a return")).expect("JSON");
        assert_eq!(answer["outcome"]["observations"][0], "The task reads two ways.");
        // A fork already under the one in use, its session's account removed, is asked no more.
        let mut removed = work_in_use.to_vec();
        removed.push(("work", AccountAct::Removed));
        removed.push(("home", AccountAct::Taken));
        let mut gone = kept.clone();
        gone.ran[0].on.account = Some("work".to_string());
        let gone = with_fork_accounts(fork_with_records(&agents, &fork, &gone), accounts(&removed), None);
        let refused = agents.inner.fork(&gone).await.expect_err("at its limit");
        assert_eq!(tokens(), ["sk-ant-oat01-home"]);
        assert!(refused.why.contains("was not answered"), "{}", refused.why);
        // The session's account is the one in use: no other would serve.
        let home_in_use = [
            ("work", AccountAct::Added),
            ("home", AccountAct::Added),
            ("home", AccountAct::Taken),
        ];
        let refused = agents.inner.fork(&under(&home_in_use)).await.expect_err("at its limit");
        assert_eq!(tokens(), ["sk-ant-oat01-home"]);
        assert!(refused.why.contains("was not answered"), "{}", refused.why);
    }

    // A fork of an item pinned to an account runs under that account whatever account its session's last try ran
    // under, and where the account is at a usage limit that no limit standing told of, it is asked no more under the
    // account in use: the item waits for its account. Fails where the fork is asked once more under the account in
    // use, as that of an item pinned to none is. One fork of a stand-in program that refuses one token: tens of
    // milliseconds.
    #[tokio::test]
    async fn a_fork_of_an_item_pinned_to_an_account_at_its_limit_is_not_asked_under_the_one_in_use() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let limit = [
            r#"{"type":"system","subtype":"init","claude_code_version":"9.9.9"}"#,
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1795129200,"rateLimitType":"seven_day"}}"#,
            r#"{"type":"result","subtype":"success","is_error":true,"api_error":"usage_limit_reached","result":"You have hit your weekly limit","total_cost_usd":0}"#,
        ];
        let printed =
            |stream: &[&str]| -> String { stream.iter().map(|line| format!("printf '%s\\n' '{line}'\n")).collect() };
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$CLAUDE_CODE_OAUTH_TOKEN\" >> '{0}/tokens'\ncat > /dev/null\n\
             if [ \"$CLAUDE_CODE_OAUTH_TOKEN\" = 'sk-ant-oat01-home' ]; then\n{1}exit 1\nfi\n{2}",
            data.display(),
            printed(&limit),
            printed(&FORK_STREAM),
        );
        std::fs::write(data.join("program.sh"), script).expect("written");
        let tokens = || {
            let given = std::fs::read_to_string(data.join("tokens")).unwrap_or_default();
            std::fs::remove_file(data.join("tokens")).expect("taken away");
            given.lines().map(str::to_string).collect::<Vec<_>>()
        };
        // The session's last try ran under `work`, the account in use; the item is pinned to `home`, at its limit.
        let mut kept = fork_records();
        kept.ran[0].on.account = Some("work".to_string());
        let mut item = fork.item.clone();
        item.account = Some(store::Pin {
            account: "home".to_string(),
            program: "claude".to_string(),
        });
        let pinned = Fork {
            item,
            ..fork_with_records(&agents, &fork, &kept)
        };
        let pinned = with_fork_accounts(pinned, default_fork_accounts(), None);
        let refused = agents.inner.fork(&pinned).await.expect_err("at its limit");
        assert_eq!(
            tokens(),
            ["sk-ant-oat01-home"],
            "asked under the pinned account alone, and no more"
        );
        assert!(refused.why.contains("was not answered"), "{}", refused.why);
    }

    // A fork of an item pinned to an account added for another program than the one that made its session is refused,
    // saying so, and runs nothing: no program goes on in a session another made. Fails where the fork is asked under
    // a program other than the account's whatever the account says. One fork, no program run.
    #[tokio::test]
    async fn a_fork_of_a_session_another_program_made_than_its_pinned_accounts_is_refused() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let mut item = fork.item.clone();
        item.account = Some(store::Pin {
            account: "home".to_string(),
            program: "codex".to_string(),
        });
        let mut elsewhere = accounts(&[
            ("work", AccountAct::Added),
            ("home", AccountAct::Added),
            ("work", AccountAct::Taken),
        ]);
        elsewhere[1].program = Some("codex".to_string());
        let pinned = Fork { item, ..fork.clone() };
        let pinned = with_fork_accounts(pinned, elsewhere, None);
        let refused = agents.inner.fork(&pinned).await.expect_err("another program's session");
        assert!(
            refused.why.contains("made by the agents' program claude") && refused.why.contains("was added for codex"),
            "{}",
            refused.why
        );
        assert_eq!(
            refused.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::OtherProgramSession)
        );
        assert!(!data.join("input").exists(), "no program was run");
    }

    fn settings_with_codex() -> (Settings, Registry) {
        let codex = "\n[agents.programs.codex]\ncommand = \"the-codex\"\n\
                     [agents.programs.codex.models]\n1 = \"gpt-6-luna\"\n2 = \"gpt-6.1-terra\"\n\
                     3 = \"gpt-6.2-sol\"\n4 = \"gpt-6.2-astra\"\n\
                     [agents.programs.codex.efforts]\n1 = \"low\"\n2 = \"medium\"\n3 = \"high\"\n4 = \"xhigh\"\n\
                     [agents.programs.codex.compact_at]\n1 = 230000\n2 = 430000\n3 = 430000\n4 = 230000\n";
        let prices: String = ["gpt-6-luna", "gpt-6.1-terra", "gpt-6.2-sol", "gpt-6.2-astra"]
            .iter()
            .map(|model| {
                format!("[agents.programs.codex.prices.\"{model}\"]\ninput = 1.0\ncached = 0.1\noutput = 5.0\n")
            })
            .collect();
        let registered =
            Registry::new(vec![Arc::new(claude::Claude), Arc::new(codex::Codex)], "claude").expect("two programs");
        let text = format!("{}{codex}{prices}", include_str!("../install.sample.toml"));
        let settings = Settings::read(&text, &registered).expect("the sample and a table of Codex's read");
        (settings, registered)
    }

    // A call under an account added for another program runs with that program, its command and its table of the
    // settings; one under none runs with none; a program the binary does not register is refused, saying so. Fails where
    // a call runs with another program than its account's. Two programs, nothing run.
    #[test]
    fn a_call_under_an_account_of_another_program_runs_with_that_program_and_its_command() {
        let (settings, registered) = settings_with_codex();
        let in_use = Programs::new(registered);
        let claude_command = settings
            .program_named("claude")
            .expect("claude's table")
            .command
            .clone();
        let agents = Agents::with_clock(
            settings,
            in_use,
            std::env::temp_dir(),
            Uuid::nil(),
            BTreeMap::new(),
            Arc::new(service::KeptTokens::new()),
            Arc::new(service::TokioClock::new(work::Time(10_000_000))),
        );
        let using = |name: &str| {
            agents
                .inner
                .using(name)
                .map(|using| (using.program.name().to_string(), using.command))
        };
        assert_eq!(
            using("codex"),
            Ok(("codex".to_string(), "the-codex".to_string())),
            "an account added for Codex"
        );
        assert_eq!(
            using("claude"),
            Ok(("claude".to_string(), claude_command.clone())),
            "an account added for Claude"
        );
        assert_eq!(
            using("nobody"),
            Err("the engine's binary registers no agents' program named nobody".to_string())
        );
    }

    // A file the engine keeps for a fork that it could not write or read is named, with the kind of failure the system
    // gave, where the fork's program ran (the calls' record, the answer's copy) as where it did not (the question, the
    // stream's record): the text with its path stays in `why`. Each is made to fail
    // by what the system itself refuses: a directory where a file is to be written, a file where a directory is to be
    // made, a link to nowhere. Fails where the cause is dropped, as `Unknown` before the program started, or as one
    // end that names no file.
    #[tokio::test]
    async fn a_fork_whose_file_cannot_be_written_or_read_says_which_file_and_why() {
        use std::io::ErrorKind::{IsADirectory, NotFound};
        type Spoil = fn(&Path, &Path);
        let cases: [(&str, ForkFile, std::io::ErrorKind, bool, Spoil); 4] = [
            ("the question", ForkFile::Question, NotFound, false, |data, base| {
                let to = data.join("nowhere").join("message.md");
                std::os::unix::fs::symlink(to, base.with_file_name(format!("{}.fork.1.message.md", name_of(base))))
                    .expect("a link to nowhere");
            }),
            ("the stream", ForkFile::Stream, IsADirectory, false, |_, base| {
                std::fs::create_dir(base.with_file_name(format!("{}.fork.1.stream.jsonl", name_of(base))))
                    .expect("a directory where the file is to be");
            }),
            ("the calls", ForkFile::Calls, IsADirectory, true, |_, base| {
                std::fs::create_dir(base.with_file_name(format!("{}.fork.1.calls", name_of(base))))
                    .expect("a directory where the file is to be");
            }),
            ("the answer", ForkFile::Answer, IsADirectory, true, |_, base| {
                std::fs::create_dir(base.with_file_name(format!("{}.fork.1.answer", name_of(base))))
                    .expect("a directory where the file is to be");
            }),
        ];
        for (what, file, kind, ran, spoil) in cases {
            let dir = tempfile::tempdir().expect("a directory");
            let data = std::path::absolute(dir.path()).expect("absolute");
            let (agents, _repo, fork) = forking(&data);
            let base = kept::base(&data, fork.work, fork.run, fork.round);
            std::fs::create_dir_all(base.parent().expect("a directory")).expect("made");
            spoil(&data, &base);
            let failed = agents.inner.fork(&fork).await.expect_err("the fork fails");
            let io = ForkIo { file, kind };
            match (failed.diagnostic.attempt, ran) {
                (ForkAttempt::Started(progress), true) => assert_eq!(progress.end, ForkEnd::OutputIo(io), "{what}"),
                (ForkAttempt::NotStarted(why), false) => {
                    assert_eq!(why, ForkPreparation::OwnFilesUnwritable(io), "{what}")
                }
                (attempt, _) => panic!("{what}: {attempt:?}"),
            }
            // What the system said, and where, is in the text for the command line and the log, not in the facts.
            assert!(
                failed.why.contains(data.to_str().expect("a path")),
                "{what}: {}",
                failed.why
            );
        }
    }

    fn name_of(base: &Path) -> String {
        base.file_name().expect("a name").to_string_lossy().to_string()
    }

    // The files of a fork that the stand-in cannot make fail are covered where each is written: the directory the fork's
    // files are in (the work's other files are read from it, so it cannot be spoiled in a fork that runs), the start
    // files (Claude has none; Codex's are written to a directory), and the stream's record that could not be opened or
    // saved. A directory that cannot be made is told by its own path, and each failure carries the system's kind. Fails
    // where a failure of the directory is told as another file, or where one of these carries no kind.
    #[tokio::test]
    async fn a_file_that_cannot_be_kept_gives_its_path_and_the_systems_kind() {
        use std::io::ErrorKind::{IsADirectory, NotADirectory};
        let dir = tempfile::tempdir().expect("a directory");
        let (standing, under) = (
            dir.path().join("standing"),
            dir.path().join("standing").join("deeper").join("file"),
        );
        std::fs::write(&standing, "").expect("a file");
        let lost = write_kept(&under, b"x").await.expect_err("under a file");
        assert_eq!(lost.kind, NotADirectory);
        let refused = KeptFailed::before_start(ForkFile::Directory)(KeptFailed {
            why: lost.why.clone(),
            kind: lost.kind,
        });
        assert_eq!(
            refused.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::OwnFilesUnwritable(ForkIo {
                file: ForkFile::Directory,
                kind: NotADirectory
            }))
        );
        assert!(
            lost.why
                .starts_with(&dir.path().join("standing").join("deeper").display().to_string()),
            "{}",
            lost.why
        );
        // The first of the start files that cannot be written is the failure, and an earlier one stays written.
        let first = dir.path().join("first");
        let files = [(first.clone(), b"1".to_vec()), (under.clone(), b"2".to_vec())];
        let lost = write_files_kept(&files).await.expect_err("the second cannot be");
        assert_eq!(lost.kind, NotADirectory);
        assert_eq!(std::fs::read(&first).expect("the first"), b"1");
        // Opened where a directory stands.
        let opened = Lines::of(dir.path())
            .err()
            .expect("a directory cannot be opened as a file");
        assert_eq!(opened.kind, IsADirectory);
        assert!(
            opened.why.starts_with(&dir.path().display().to_string()),
            "{}",
            opened.why
        );
        // The fork's two ways to name it.
        let (stream, answer) = (lost.ends(ForkFile::Stream), opened.ends(ForkFile::Answer));
        assert_eq!(
            stream,
            ForkEnd::OutputIo(ForkIo {
                file: ForkFile::Stream,
                kind: NotADirectory
            })
        );
        assert_eq!(
            answer,
            ForkEnd::OutputIo(ForkIo {
                file: ForkFile::Answer,
                kind: IsADirectory
            })
        );
        let refused = KeptFailed::before_start(ForkFile::StartFiles)(opened);
        assert_eq!(
            refused.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::OwnFilesUnwritable(ForkIo {
                file: ForkFile::StartFiles,
                kind: IsADirectory
            }))
        );
    }

    // Fails where a version a message would give in another form than the records keep, or cut, is taken for one it
    // gives as kept, as the design tree's entries given for their names.
    #[test]
    fn a_block_a_message_forms_for_the_round_is_not_given_as_kept() {
        let (flow, _) = engineer();
        let words = context::resend::Words::read(
            include_str!("../../../flow/agents/message/given.toml"),
            include_str!("../../../flow/agents/message/results.toml"),
        )
        .expect("the flow's words read");
        let as_kept = |block: &str, content: String| {
            let declared = flow.blocks.get(&BlockId::from(block));
            assert!(declared.is_some(), "{block}");
            let version = context::message::Version {
                content,
                ..Default::default()
            };
            words.given_as_kept(declared, None, &version, false)
        };
        // Whether a block is a choice is as the round's version declares it, and else as the flow does now.
        let choice = flow.blocks.get(&BlockId::from("work_result"));
        assert!(context::resend::is_choice(choice, None));
        assert!(!context::resend::is_choice(choice, Some("what = \"Text.\"")));
        assert!(context::resend::is_choice(None, Some("values = [\"yes\", \"no\"]")));
        // A block's own bound on what a message gives of a version, as `fork_runs` has, cuts below the message's: as
        // the flow declares it now, or as the round's version did.
        assert!(!as_kept("fork_runs", "x".repeat(12_001)));
        let bounded = context::message::Version {
            content: "123456".to_string(),
            ..Default::default()
        };
        assert!(!words.given_as_kept(None, Some("given_bytes = 5\n"), &bounded, false));
        assert!(words.given_as_kept(None, Some("given_bytes = 6\n"), &bounded, false));
        // A version a message leaves part of out is not given as kept, whatever its block says.
        assert!(!words.given_as_kept(None, Some("given_bytes = 6\n"), &bounded, true));
        // A block that nothing declares may be given in any form.
        assert!(!words.given_as_kept(None, None, &context::message::Version::default(), false));
        for block in ["tree_entries", "check", "tree", "head"] {
            assert!(!as_kept(block, "x".to_string()), "{block}");
        }
        assert!(as_kept("plan_agent", "x".to_string()));
        assert!(!as_kept("plan_agent", "x".repeat(64_001)));
    }

    /// The message round 2 of run 7 was told: its section of `plan_agent` at version 1.
    const TOLD: &str = "# Why you are run\n\n## `plan_agent`, version 1, new, written by line\n\n```\nOld.\n```\n";

    /// The fork of [`forking`] asked to be sent the message of round 2 of run 7 again: that round follows round 1 in its
    /// session, ran on another effort, and was told [`TOLD`]; round 1's stream names the message `old-message`.
    fn resending(data: &Path, replacements: Vec<context::resend::Replacement>) -> (Agents, git::tests::Repo, Fork) {
        let (agents, repo, fork) = forking(data);
        let mut work = fork_records();
        work.records.push_rounds(Began {
            run: RunId(7),
            at: Seq(6),
        });
        work.records.push_returned(Returned {
            run: RunId(7),
            at: Seq(8),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        let mut later = work.ran[0].clone();
        later.at = Seq(7);
        later.round = 2;
        work.ran.push(later);
        let first = kept::base(data, fork.work, fork.run, 1);
        std::fs::create_dir_all(first.parent().expect("a directory")).expect("made");
        std::fs::write(kept::at(&first, 1).0, "# Round 1\n").expect("kept");
        std::fs::write(
            kept::stream_at(&first, 1),
            r#"{"type":"assistant","uuid":"old-message"}"#,
        )
        .expect("kept");
        let told = kept::at(&kept::base(data, fork.work, fork.run, 2), 1).0;
        std::fs::write(told, TOLD).expect("kept");
        let words = context::resend::Words::read(
            include_str!("../../../flow/agents/message/given.toml"),
            include_str!("../../../flow/agents/message/results.toml"),
        )
        .expect("the flow's words read");
        let resend = service::ForkResend {
            run: RunId(7),
            round: 2,
            words: Some(words),
            replacements,
            model: "claude-opus-5-5".to_string(),
            effort: Some("xhigh".to_string()),
        };
        let fork = Fork {
            resend: Some(resend),
            question: String::new(),
            into: String::new(),
            ..fork_with_records(&agents, &fork, &work)
        };
        (agents, repo, fork)
    }

    /// The texts of the user messages the stand-in was sent.
    fn sent(data: &Path) -> Vec<String> {
        let input = std::fs::read_to_string(data.join("input")).expect("what it was sent");
        (input.lines())
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("a message"))
            .map(|line| {
                line["message"]["content"][0]["text"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string()
            })
            .collect()
    }

    // A resent message goes alone, as it was kept, to a fork begun at the end of the round before it, on the resent
    // round's effort. Fails where the fork's first message or where to answer goes with it, the fork begins at the
    // session's end or runs as the round before did, or the round's own files change.
    #[tokio::test]
    async fn a_resent_message_is_sent_alone_to_a_fork_begun_at_the_round_before() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = resending(&data, Vec::new());
        // Every file of the two rounds that stood before the fork.
        let kept_files = || -> BTreeMap<PathBuf, Vec<u8>> {
            (1..=2)
                .flat_map(|round| {
                    let base = kept::base(&data, fork.work, fork.run, round);
                    [kept::at(&base, 1).0, kept::stream_at(&base, 1)]
                })
                .filter_map(|at| std::fs::read(&at).ok().map(|bytes| (at, bytes)))
                .collect()
        };
        let before = kept_files();
        assert_eq!(before.len(), 3, "{before:?}");
        let forked = agents.inner.fork(&fork).await.expect("the fork is asked");
        assert_eq!(sent(&data), [TOLD]);
        assert!(forked.answer.expect("a return").contains("observations"));
        let args = std::fs::read_to_string(data.join("args")).expect("its arguments");
        let args: Vec<&str> = args.lines().collect();
        let after = |flag: &str| args.iter().position(|a| *a == flag).map(|i| args[i + 1]);
        assert_eq!(after("--resume-session-at"), Some("old-message"));
        assert_eq!(after("--effort"), Some("xhigh"));
        assert_eq!(after("--model"), Some("claude-opus-5-5"));
        assert_eq!(kept_files(), before);
    }

    #[tokio::test]
    async fn a_reopened_store_resumes_compacted_notice_context_and_replays_the_original() {
        use store::Storage;
        let dir = tempfile::tempdir().unwrap();
        let data = std::path::absolute(dir.path()).unwrap();
        let (agents, _repo, fork) = resending(&data, Vec::new());
        let (flow, words) = engineer();
        let mut sim = context::sim::Sim::of(flow, words);
        sim.wrote("dependencies", "", Some("ready"), decide::Outsider::Outside);
        sim.writes("background", "Greet the user.");
        let start = sim.round().unwrap();
        sim.hands_in(&start, &[("place", "The branch and worktree.", None)]);
        let first = sim.round().unwrap();
        let original = sim.enter_with_notice(&first, sim.begins(&first), Some((1, "Merge main only where needed.")));
        sim.tries(&first, 1, original.fills);
        sim.returns(
            &first,
            Came::hands_in(vec![engine::Handed {
                block: "tree_entries".into(),
                content: "principle lean-agent-input".into(),
                matters: true,
                value: None,
            }]),
            1,
        );
        let next = sim.round().unwrap();
        assert_eq!(sim.line(&first), sim.line(&next));
        assert!(!sim.begins(&next), "compaction keeps the session");
        let path = data.join(store::FILE);
        let mut store = store::Store::open(&path).unwrap();
        let (_, number) = store
            .add(
                &store::First {
                    title: "Greet".into(),
                    level: None,
                    project: Some("trial".into()),
                    depends_on: Vec::new(),
                    tags: Vec::new(),
                    continues: None,
                },
                "engineer",
                work::Time(1),
                &sim.work,
                store::Dependents::default(),
            )
            .unwrap();
        let write = |store: &mut store::Store, revision, text: Option<&str>| {
            let actor = work::Actor::Architect {
                project: "trial".into(),
                work: 1,
                run: RunId(1),
                call: HaltId(revision),
            };
            let notice = store::ProjectNotice {
                revision,
                text: text.map(str::to_string),
            };
            store
                .keep_project_notice(&actor, "Coordinate work.", work::Time(revision), &notice)
                .unwrap();
        };
        write(&mut store, 1, Some("Merge main only where needed."));
        let mut resend = fork.resend.unwrap();
        resend.run = first.run;
        resend.round = first.number;
        let base = kept::base(&data, number, first.run, first.number);
        std::fs::create_dir_all(base.parent().unwrap()).unwrap();
        keep_told(&base, 1, &kept::at(&base, 1).0, &original.text)
            .await
            .unwrap();
        write(&mut store, 2, Some("Batch changes before requesting CI."));
        for active in [true, false] {
            if !active {
                write(&mut store, 3, None);
            }
            drop(store);
            store = store::Store::open(&path).unwrap();
            sim.work = store.load(number).unwrap();
            let state = store.project_notice("trial").unwrap().unwrap();
            let current = state.text.as_deref().map(|text| (state.revision, text));
            let resumed = sim.enter_with_notice(&next, sim.begins(&next), current);
            assert!(!resumed.text.contains("Merge main only where needed."));
            assert_eq!(resumed.text.contains("Batch changes before requesting CI."), active);
            assert_eq!(
                resumed.text.contains("All earlier project notices have expired."),
                !active
            );
            let replayed = agents.inner.resent_message(number, &resend).await.unwrap();
            assert_eq!(replayed, original.text);
        }
    }

    // A replaced section reaches the program and nothing else differs; a section the message does not hold starts no
    // program. Fails where the message goes unchanged, or a fork is started for a section there is none of.
    #[tokio::test]
    async fn a_resent_message_has_its_replaced_section_or_starts_no_program() {
        let replaced = |shown| context::resend::Replacement {
            block: "plan_agent".to_string(),
            shown,
            text: "## `plan_agent`, version 2\n\n```\nNew.\n```".to_string(),
        };
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = resending(&data, vec![replaced(1)]);
        agents.inner.fork(&fork).await.expect("the fork is asked");
        assert_eq!(
            sent(&data),
            ["# Why you are run\n\n## `plan_agent`, version 2\n\n```\nNew.\n```\n"]
        );

        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = resending(&data, vec![replaced(3)]);
        let refused = agents.inner.fork(&fork).await.expect_err("no such section");
        assert_eq!(
            refused.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::Resend(service::ResendProblem::SectionMissing {
                block: "plan_agent".to_string(),
                shown: 3
            }))
        );
        assert!(!data.join("input").exists(), "no program was started");
    }

    // A message that was not kept starts no program, and a return that asks for tools is given whole. Fails where a fork
    // is paid for with nothing to send, or a return without an outcome is told as none.
    #[tokio::test]
    async fn a_resend_needs_the_kept_message_and_gives_a_return_that_asks_for_tools() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = resending(&data, Vec::new());
        let told = kept::at(&kept::base(&data, fork.work, fork.run, 2), 1).0;
        std::fs::remove_file(&told).expect("removed");
        let refused = agents.inner.fork(&fork).await.expect_err("nothing to send");
        assert_eq!(
            refused.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::Resend(service::ResendProblem::NoMessage))
        );
        assert!(!data.join("input").exists(), "no program was started");

        // A message longer than is kept whole is not sent in part.
        std::fs::write(
            &told,
            "x".repeat(usize::try_from(kept::BOUNDS.message).expect("fits") + 1),
        )
        .expect("kept");
        let refused = agents.inner.fork(&fork).await.expect_err("not whole");
        assert_eq!(
            refused.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::Resend(service::ResendProblem::NoMessage))
        );
        assert!(!data.join("input").exists(), "no program was started");

        std::fs::write(&told, TOLD).expect("kept");
        let mut stream = FORK_STREAM.to_vec();
        stream.truncate(3);
        stream.push(
            r#"{"type":"result","subtype":"success","is_error":false,"total_cost_usd":0.2,"model_usage_since_last_result":{"m":{"costUSD":0.2}},"usage":{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":9000,"output_tokens":10},"structured_output":{"tools":{"query":[{"sql":"SELECT 1"}]}}}"#,
        );
        write_program(&data, &stream);
        let forked = agents.inner.fork(&fork).await.expect("the fork is asked");
        assert!(forked.answer.expect("a return").contains("SELECT 1"));
    }

    #[tokio::test]
    async fn a_fork_runs_on_its_sessions_round_command_line_in_the_worktree_and_keeps_its_answer() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, repo, fork) = forking(&data);
        let session = session::session(Uuid::nil(), WorkNumber(3), "engineer", 0);
        let place = git::place(&data, &git::tag(&Uuid::nil()), WorkNumber(3));
        let forked = agents.inner.fork(&fork).await.expect("the fork is asked");
        let answer: serde_json::Value =
            serde_json::from_str(forked.answer.as_deref().expect("a return")).expect("JSON");
        assert_eq!(answer["outcome"]["observations"][0], "The task reads two ways.");
        assert_eq!(forked.read, Some(9000));
        assert_eq!(forked.took.usd_micros, 500_000);
        let on = forked.on.as_ref().expect("what the fork ran on");
        assert_eq!(
            (on.program.as_str(), on.model.as_str(), on.account.as_deref()),
            ("claude", "claude-sonnet-5-5", Some(forked.account.as_str()))
        );
        // It was sent two messages, the first the same for every fork and the second its question, and it took the
        // tokens of both.
        let input = std::fs::read_to_string(data.join("input")).expect("what it was sent");
        let said: Vec<String> = (input.lines())
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect("a message"))
            .map(|line| {
                line["message"]["content"][0]["text"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string()
            })
            .collect();
        let projects = agents.inner.projects.get();
        let carried = projects["example"].as_ref().expect("the project is carried");
        let first = &carried.beside.cost.fork.first;
        assert!(!first.is_empty(), "the flow's words give the first message");
        // The question is followed by the flow's words that say where the answer is written.
        let into = flow::agents::fill(&carried.beside.cost.fork.into, &[("block", "found")]);
        assert!(into.contains("outputs.found"), "{into}");
        let no_tools = &carried.beside.cost.fork.no_tools;
        assert!(no_tools.contains("`tools`"), "{no_tools}");
        let question = format!("{}\n\n{into} {no_tools}", fork.question);
        assert_eq!(said, [first.clone(), question.clone()]);
        assert_eq!(
            (
                forked.took.uncached_tokens,
                forked.took.cached_tokens,
                forked.took.output_tokens
            ),
            (100 + 20, 9000 + 9100, 10 + 20)
        );
        // Its round ended at a thousand seconds: the cache let the session go 5,400 seconds ago.
        assert_eq!(forked.expired, Some(90));
        assert!(std::path::Path::new(&forked.kept).is_file(), "{}", forked.kept);
        // Given the session's own command line: what it began with, its model and effort, resumed and forked.
        let args = std::fs::read_to_string(data.join("args")).expect("its arguments");
        let args: Vec<&str> = args.lines().collect();
        let after = |flag: &str| args.iter().position(|a| *a == flag).map(|i| args[i + 1]);
        assert_eq!(after("--append-system-prompt"), Some("THE SYSTEM PROMPT"));
        assert_eq!(after("--json-schema"), Some(FORK_FORM));
        assert_eq!(after("--model"), Some("claude-sonnet-5-5"));
        assert_eq!(after("--effort"), Some("high"));
        // Its program is told to compact it at the most it takes, not at the installation's 500,000 its round was
        // given, so that a round that ended near that number finds room in it.
        assert_eq!(after("--autocompact"), Some("1000000"));
        assert_eq!(after("--resume"), Some(session.to_string().as_str()));
        assert_eq!(args.last(), Some(&"--fork-session"));
        // The session's line is given the worktree as a round of it is: its edits allowed by its absolute path, and
        // the path a directory of its own.
        let worktree_path = place.dir.to_string_lossy().trim_end_matches('/').to_string();
        let given_after = |flag: &str| {
            args.iter()
                .enumerate()
                .filter(|(_, a)| **a == flag)
                .map(|(i, _)| args[i + 1])
                .collect::<Vec<_>>()
        };
        assert!(given_after("--add-dir").contains(&worktree_path.as_str()), "{args:?}");
        let rule = format!("Edit(/{worktree_path}/**)");
        let allowed = args
            .iter()
            .position(|a| *a == "--allowedTools")
            .expect("the allowed rules");
        assert!(
            args[allowed + 1..]
                .iter()
                .take_while(|a| !a.starts_with("--"))
                .any(|a| *a == rule),
            "{args:?}"
        );
        assert!(!args.contains(&"Edit(./**)"), "{args:?}");
        let refused_edits = |args: &[&str]| {
            let refused = args
                .iter()
                .position(|arg| *arg == "--disallowedTools")
                .expect("the refused rules");
            let tools = &args[refused + 1..];
            ["Edit", "Write"].map(|tool| {
                tools
                    .iter()
                    .take_while(|arg| !arg.starts_with("--"))
                    .any(|arg| *arg == tool)
            })
        };
        assert_eq!(refused_edits(&args), [false, false]);
        let cwd = std::fs::read_to_string(data.join("cwd")).expect("where it ran");
        let worktree = std::fs::canonicalize(&place.dir).expect("the worktree");
        assert_eq!(std::fs::canonicalize(cwd.trim()).expect("a directory"), worktree);
        // What it was asked and answered is kept beside the round's; its hooks' files are taken away.
        let kept = |n: usize, what: &str| {
            let base = kept::base(&data, WorkNumber(3), RunId(7), 1);
            let name = base.file_name().expect("a name").to_string_lossy().to_string();
            base.with_file_name(format!("{name}.fork.{n}.{what}"))
        };
        assert_eq!(std::fs::read_to_string(kept(1, "message.md")).expect("kept"), question);
        assert!(
            std::fs::read_to_string(kept(1, "answer"))
                .expect("kept")
                .contains("two ways")
        );
        for gone in ["compacted", "again.md", "words.json"] {
            assert!(!kept(1, gone).exists(), "{gone}");
        }
        // What the session cost before, its rounds and its pings, does not change what the fork cost: the program's
        // results say what each message spent; it held what its last round's prompt held. The ping, at six thousand
        // seconds, was the session's last call.
        let mut paid = fork_records();
        paid.sessions.push(work::Session {
            at: Seq(6),
            line: "engineer".to_string(),
            why: Why::Owner,
        });
        let spent = |usd_micros, context_tokens| Spent {
            took: Took {
                usd_micros,
                ..Took::NOTHING
            },
            context_tokens,
            ..Spent::NOTHING
        };
        paid.spent.insert((RunId(7), 1), spent(100_000, Some(10_000)));
        paid.pinged.push(work::Pinged {
            at: Seq(5),
            line: "engineer".to_string(),
            session: 0,
            spent: spent(50_000, None),
            failed: None,
            on: None,
        });
        let again = Fork {
            reads_only: true,
            ..fork_with_records(&agents, &fork, &paid)
        };
        let forked = agents.inner.fork(&again).await.expect("asked again");
        let args = std::fs::read_to_string(data.join("args")).expect("the read-only fork's arguments");
        assert_eq!(refused_edits(&args.lines().collect::<Vec<_>>()), [true, true]);
        assert_eq!(forked.took.usd_micros, 500_000);
        assert_eq!(forked.held, Some(10_000));
        assert_eq!(forked.expired, Some(6));
        assert!(kept(2, "answer").is_file());
        // A work that has not ended, its worktree gone, is not forked in a directory made for it.
        std::fs::remove_dir_all(&place.dir).expect("removed");
        let refused = agents.inner.fork(&fork).await.expect_err("refused");
        assert_eq!(refused.why, "W3 has not ended, and its worktree is not there.");
        assert!(!place.dir.exists());
        // A work that has ended, its worktree gone, is forked in a checkout of its kept branch at the worktree's place,
        // taken away after; the branch stays.
        git::tests::run(&repo.project.repo, &["branch", &place.branch]);
        let ended = Fork { ended: true, ..fork };
        agents.inner.fork(&ended).await.expect("asked in a checkout");
        let cwd = std::fs::read_to_string(data.join("cwd")).expect("where it ran");
        let at = std::fs::canonicalize(&data)
            .expect("the data")
            .join(place.dir.strip_prefix(&data).expect("in the data"));
        assert_eq!(Path::new(cwd.trim()), at);
        let listed = std::fs::read_to_string(data.join("listed")).expect("what it held");
        assert!(listed.lines().any(|f| f == "greeting.txt"), "{listed}");
        assert!(!place.dir.exists());
        let worktrees = git::tests::run(&repo.project.repo, &["worktree", "list", "--porcelain"]);
        assert_eq!(worktrees.lines().filter(|l| l.starts_with("worktree ")).count(), 1);
        git::tests::run(&repo.project.repo, &["rev-parse", "--verify", &place.reference()]);
        // The work's own worktree, on its branch, is left to the work's end; a checkout with no branch that an earlier
        // fork left there is taken away.
        let dir = place.dir.display().to_string();
        git::tests::run(&repo.project.repo, &["worktree", "add", &dir, &place.branch]);
        agents.inner.fork(&ended).await.expect("asked in the work's worktree");
        assert!(place.dir.join("greeting.txt").is_file());
        git::tests::run(&repo.project.repo, &["worktree", "remove", "--force", &dir]);
        git::tests::run(
            &repo.project.repo,
            &["worktree", "add", "--detach", &dir, &place.branch],
        );
        agents.inner.fork(&ended).await.expect("asked in what was left");
        assert!(!place.dir.exists());
        // The work's worktree whose checkout was cut, locked as one being added and missing a file, is no worktree to
        // run in: the fork is asked in a checkout made for it, which is taken away after.
        git::tests::run(&repo.project.repo, &["worktree", "add", &dir, &place.branch]);
        std::fs::remove_file(place.dir.join("greeting.txt")).expect("a file the cut checkout did not write");
        let admin = repo
            .project
            .repo
            .join(".git/worktrees")
            .join(place.dir.file_name().expect("a name"));
        std::fs::write(admin.join("locked"), "initializing").expect("the lock is written");
        agents.inner.fork(&ended).await.expect("asked in a checkout made again");
        let listed = std::fs::read_to_string(data.join("listed")).expect("what it held");
        assert!(listed.lines().any(|f| f == "greeting.txt"), "{listed}");
        assert!(!place.dir.exists());
        let worktrees = git::tests::run(&repo.project.repo, &["worktree", "list", "--porcelain"]);
        assert_eq!(worktrees.lines().filter(|l| l.starts_with("worktree ")).count(), 1);
    }

    /// A call of the model's, as the stand-in program's stream says it of the fork's first message and of its question.
    const FIRST_CALL: &str = r#"{"type":"assistant","message":{"id":"m1","model":"claude-sonnet-5-5","usage":{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":9000,"output_tokens":10}},"parent_tool_use_id":null}"#;
    const SECOND_CALL: &str = r#"{"type":"assistant","message":{"id":"m2","model":"claude-sonnet-5-5","usage":{"input_tokens":20,"cache_creation_input_tokens":0,"cache_read_input_tokens":9100,"output_tokens":20}},"parent_tool_use_id":null}"#;

    #[test]
    fn fork_prices_only_look_up_distinct_models_of_unreported_calls() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let (_, prices) = fork_inputs(&agents, &fork, &with_reports(fork_records()));
        let program = agents.inner.using("claude").expect("Claude is configured").program;
        let fit = |lines: &[&str]| {
            let mut stream = cli::Stream::of(&program);
            for line in lines {
                stream.line(line.as_bytes());
            }
            let before = decide::entries_read();
            let learned = agents.inner.fork_prices(program.as_ref(), &prices, &stream);
            (decide::entries_read() - before, learned.len())
        };
        assert_eq!(fit(&[FIRST_CALL, FORK_STREAM[3], SECOND_CALL, FORK_STREAM[5]]), (0, 0));
        assert_eq!(fit(&[FIRST_CALL, SECOND_CALL]), (1, 1));
        let other = SECOND_CALL
            .replace("claude-sonnet-5-5", "claude-opus-5-5")
            .replace("\"m2\"", "\"m3\"");
        assert_eq!(fit(&[FIRST_CALL, SECOND_CALL, &other]), (2, 1));
    }

    #[tokio::test]
    async fn a_completed_fork_and_its_recovered_stream_count_the_same_usage() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let question = FORK_STREAM[5].replace(r#""input_tokens":20,"#, "");
        write_program(&data, &[FORK_STREAM[0], FORK_STREAM[3], SECOND_CALL, &question]);
        let forked = agents.inner.fork(&fork).await.expect("the question was answered");
        assert!(forked.answer.is_some());
        let recovered = agents
            .inner
            .fork_spent(&fork_left_from(&fork, 1, Default::default()))
            .await;
        assert_eq!(
            (
                recovered.uncached_tokens,
                recovered.cached_tokens,
                recovered.output_tokens
            ),
            (120, 18_100, 30)
        );
        assert_eq!(recovered.cache_written_tokens, Some(0));
        assert_eq!(recovered.usd_micros, 500_000);
        assert_eq!(forked.took, recovered);

        let (fork, prices) = fork_inputs(&agents, &fork, &with_reports(fork_records()));
        let base = kept::base(&data, fork.work, fork.run, fork.round);
        let at = |what: &str| base.with_file_name(format!("{}.fork.2.{what}", name_of(&base)));
        // Keep both calls in one unfinished span so that their order relative to the hook's write does not affect usage.
        let printed = format!("{}\n{FIRST_CALL}\n", FORK_STREAM[0]);
        let hook = format!("{SECOND_CALL}\n");
        let program = format!(
            "#!/bin/sh\ncat > /dev/null\nprintf '%s' '{printed}'\nprintf '%s' '{hook}' > '{}'\n",
            at("calls").display()
        );
        std::fs::write(data.join("program.sh"), program).expect("the stand-in supplies a hook call");
        let failed = agents
            .inner
            .fork(&fork)
            .await
            .expect_err("the fork has calls and no results");
        let live = failed.took.expect("the fork's partial spend");
        assert_eq!(
            (
                live.uncached_tokens,
                live.cache_written_tokens,
                live.cached_tokens,
                live.output_tokens
            ),
            (120, Some(0), 18_100, 30)
        );
        assert_eq!((live.usd_micros, live.unpriced), (6_240, false));

        // Replay the files as they stood before the live carrier took the hook line into the stream.
        std::fs::write(at("stream.jsonl"), printed).expect("the printed lines");
        std::fs::write(at("calls"), hook).expect("the hook line");
        let left = fork_left_from(&fork, 2, prices);
        assert_eq!(agents.inner.fork_spent(&left).await, live);

        std::fs::remove_file(at("calls")).expect("remove the fixture file");
        std::fs::create_dir(at("calls")).expect("a directory in place of the hook file");
        assert_eq!(agents.inner.fork_spent(&left).await, Took::not_known());
    }

    // A program's output may hold empty lines. They are no lines of its stream, as replay and recovery read it, so they
    // make no line unreadable and a spend its results tell stays priced. Fails where the live feed takes an empty line
    // for an unreadable one, which marks the fork's cost as not known.
    #[tokio::test]
    async fn empty_lines_in_a_forks_stream_change_neither_its_answer_nor_its_spend() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let plain = agents.inner.fork(&fork).await.expect("the question was answered");
        assert!(
            !plain.took.unpriced,
            "the results of the stream tell what the fork cost"
        );
        let spaced: Vec<&str> = std::iter::once("")
            .chain(FORK_STREAM.into_iter().flat_map(|line| [line, ""]))
            .collect();
        write_program(&data, &spaced);
        let spaced = agents.inner.fork(&fork).await.expect("the question was answered");
        assert_eq!(spaced.answer, plain.answer);
        assert_eq!(spaced.took, plain.took);
    }

    // A fork whose program ended with the first message answered and the question not is no answer, which the first
    // message's return is not taken for, and it says what the call it made cost, and how many processes its program
    // left running, which were stopped, for the work to keep. The stand-in program, one fork: a few tens of
    // milliseconds, the leftover's ending on TERM a few more.
    #[tokio::test]
    async fn a_fork_whose_program_ended_one_message_is_not_answered_and_gives_what_it_cost() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        write_program(&data, &[FORK_STREAM[0], FORK_STREAM[3]]);
        std::fs::write(data.join("leave"), "").expect("written");
        let failed = agents
            .inner
            .fork(&fork)
            .await
            .expect_err("the question was not answered");
        assert_eq!(
            failed.why,
            "The fork's question was not answered: its program ended 1 of the fork's 2 messages."
        );
        assert_eq!(
            *failed.diagnostic,
            ForkDiagnostic::started(ForkProgress {
                end: ForkEnd::Incomplete { ended: 1, expected: 2 },
                question_calls: None,
                problem: None,
            })
        );
        let took = failed.took.expect("what its call cost");
        assert_eq!(
            (took.uncached_tokens, took.cached_tokens, took.output_tokens),
            (100, 9000, 10)
        );
        assert_eq!(took.usd_micros, 200_000);
        assert!(failed.to_string().contains(" It cost $"), "{failed}");
        assert_eq!(failed.left, 1, "what the fork's program left is counted");
    }

    #[tokio::test]
    async fn a_fork_that_exits_after_its_opening_reports_the_connection_error() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let program = write_program(&data, &[FORK_STREAM[0], FIRST_CALL, FORK_STREAM[3]]);
        let mut script = std::fs::OpenOptions::new()
            .append(true)
            .open(program)
            .expect("the program");
        std::io::Write::write_all(&mut script, b"echo 'connect ECONNREFUSED' >&2\nexit 1\n")
            .expect("the exit and error");
        drop(script);
        let failed = agents.inner.fork(&fork).await.expect_err("the question had no result");
        assert_eq!(
            failed.diagnostic.attempt,
            ForkAttempt::Started(ForkProgress {
                end: ForkEnd::Incomplete { ended: 1, expected: 2 },
                question_calls: None,
                problem: Some(ForkProblem::Reported(Failure::Offline)),
            })
        );
    }

    #[tokio::test]
    async fn a_fork_that_exits_after_an_authentication_error_reports_the_opening_failure() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let opening = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"api_error_status":401,"errors":["401 Unauthorized"],"usage":{"input_tokens":0,"cache_read_input_tokens":0,"cache_creation_input_tokens":0,"output_tokens":0}}"#;
        for question_call in [None, Some(SECOND_CALL)] {
            let lines: Vec<_> = [FORK_STREAM[0], opening].into_iter().chain(question_call).collect();
            write_program(&data, &lines);
            let failed = agents.inner.fork(&fork).await.expect_err("the question had no result");
            assert_eq!(
                failed.diagnostic.attempt,
                ForkAttempt::Started(ForkProgress {
                    end: ForkEnd::Incomplete { ended: 1, expected: 2 },
                    question_calls: question_call.map(|_| true),
                    problem: Some(ForkProblem::OpeningReported(Failure::CannotRun)),
                })
            );
        }
    }

    // The fork's cleanup after a start of the reopened work took its checkout up: the checkout is the work's worktree now,
    // and stays, with the work's temporary directory. Under a second: a repository on disk; no other test cleans up after such a start.
    #[tokio::test]
    async fn a_fork_leaves_the_checkout_a_start_has_attached_to_the_works_branch() {
        use crate::git::tests::{Repo, run};
        let repo = Repo::new("true");
        let work = WorkNumber(1);
        let place = repo.place(work);
        let started = git::start(&repo.project, &place, "main", "main", ()).await;
        started.expect("the work starts");
        let temp = tempfile::tempdir().expect("a directory");
        removed(&repo.project, &tokio::sync::Mutex::new(()), &place, temp.path(), work).await;
        assert_eq!(run(&place.dir, &["symbolic-ref", "HEAD"]), place.reference());
        assert!(temp.path().is_dir(), "the reopened work's directory stays");
    }

    #[tokio::test]
    async fn a_fork_of_an_ended_work_whose_checkout_cannot_be_made_reports_the_checkout() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, mut fork) = forking(&data);
        fork.ended = true;
        let place = git::place(&data, &git::tag(&Uuid::nil()), fork.work);
        std::fs::remove_dir(&place.dir).expect("removed the empty checkout");
        let failed = agents.inner.fork(&fork).await.expect_err("the branch does not exist");
        assert_eq!(
            failed.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::WorktreeUnavailable)
        );
        assert!(failed.took.is_none());
    }

    /// An ended work's fork with the branch there and no worktree: what stands in is made for it.
    fn ended_with_its_branch(data: &Path) -> (Agents, git::tests::Repo, Fork, git::Place) {
        let (agents, repo, mut fork) = forking(data);
        fork.ended = true;
        let place = git::place(data, &git::tag(&Uuid::nil()), fork.work);
        std::fs::remove_dir(&place.dir).expect("removed the empty checkout");
        git::tests::run(&repo.project.repo, &["branch", &place.branch, "main"]);
        (agents, repo, fork, place)
    }

    fn repository_of(agents: &Agents, fork: &Fork) -> Arc<tokio::sync::Mutex<()>> {
        agents.inner.of(&fork.item).expect("the project").repository.clone()
    }

    // A fork of an ended work, whose end removed its temporary directory, is given one and leaves none behind. Fails
    // where the fork's directory stays with no work to remove it. About a hundred milliseconds, one fork of a stand-in.
    #[tokio::test]
    async fn a_fork_of_an_ended_work_leaves_it_no_temporary_directory() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork, _place) = ended_with_its_branch(&data);
        agents.inner.fork(&fork).await.expect("the fork answers");
        let own = tools::work_dir(&data.join("temp"), &git::tag(&Uuid::nil()), fork.work);
        assert_eq!(
            std::fs::read_to_string(data.join("tmpdir")).expect("its `TMPDIR`, a directory as it started"),
            own.display().to_string()
        );
        assert!(!own.exists());
    }

    // A fork of an ended work names its checkout holding the repository: none is made while another holds it. Fails
    // where the fork adds the worktree without the lock. About a hundred milliseconds, 50 of them the wait that shows
    // that nothing is made.
    #[tokio::test]
    async fn a_fork_of_an_ended_work_makes_no_checkout_while_the_repository_is_held() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork, place) = ended_with_its_branch(&data);
        let repository = repository_of(&agents, &fork);
        let held = repository.lock().await;
        let asked = agents.inner.fork(&fork);
        tokio::pin!(asked);
        tokio::select! {
            _ = &mut asked => panic!("the fork ran while the repository was held"),
            () = tokio::time::sleep(std::time::Duration::from_millis(50)) => {}
        }
        assert!(!place.dir.exists(), "a checkout was made while the repository was held");
        drop(held);
        asked.await.expect("the fork answers");
        assert!(!place.dir.exists(), "what stood in was taken away");
    }

    // A fork of an ended work that its asker gives up while it waits, for the turn at the work's place or for the
    // repository, ends then, while the other still holds what it waited for, and makes no checkout. Fails where either
    // wait does not give way, as the two seconds it is given run out. Tens of milliseconds.
    #[tokio::test]
    async fn a_fork_of_an_ended_work_given_up_while_it_waits_ends_and_makes_no_checkout() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, mut fork, place) = ended_with_its_branch(&data);
        let ends = std::time::Duration::from_secs(2);
        let soon = std::time::Duration::from_millis(1);

        let at_place = agents.inner.place_lock(fork.work);
        let held = at_place.clone().lock_owned().await;
        let (cut, told) = tokio::sync::watch::channel(false);
        fork.cut = told;
        {
            let asked = agents.inner.fork(&fork);
            tokio::pin!(asked);
            // The map of turns, this clone and the guard above hold the turn; a fourth holder is the fork, waiting.
            while Arc::strong_count(&at_place) < 4 {
                tokio::select! {
                    _ = &mut asked => panic!("the fork did not wait for the turn at the place"),
                    () = tokio::time::sleep(soon) => {}
                }
            }
            cut.send(true).expect("the fork listens");
            let ended = tokio::time::timeout(ends, asked)
                .await
                .expect("it ends waiting for the turn");
            let failed = ended.expect_err("given up");
            assert_eq!(
                failed.diagnostic.attempt,
                ForkAttempt::NotStarted(ForkPreparation::GivenUp)
            );
        }
        drop(held);

        let repository = repository_of(&agents, &fork);
        let _held = repository.lock().await;
        let (cut, told) = tokio::sync::watch::channel(false);
        fork.cut = told;
        let asked = agents.inner.fork(&fork);
        tokio::pin!(asked);
        // With the turn at the place taken, the fork waits for the repository.
        while agents.inner.place_lock(fork.work).try_lock().is_ok() {
            tokio::select! {
                _ = &mut asked => panic!("the fork did not wait for the repository"),
                () = tokio::time::sleep(soon) => {}
            }
        }
        cut.send(true).expect("the fork listens");
        let ended = tokio::time::timeout(ends, asked)
            .await
            .expect("it ends waiting for the repository");
        let failed = ended.expect_err("given up");
        assert_eq!(
            failed.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::GivenUp)
        );
        assert!(!place.dir.exists(), "a checkout was made");
    }

    // The files of what stands in are written without the repository: what waits for it behind the fork is given it
    // while the checkout is still named as one being added. Fails where they are written holding it. Tens of
    // milliseconds.
    #[tokio::test]
    async fn a_fork_of_an_ended_work_writes_its_checkouts_files_without_the_repository() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, repo, fork, place) = ended_with_its_branch(&data);
        let repository = repository_of(&agents, &fork);
        (agents.inner.preview(&fork, &Default::default()).await).expect("previewed");
        assert!(!place.dir.exists(), "a preview makes no checkout");
        let asked = agents.inner.fork(&fork);
        let waiter = async {
            loop {
                let held = repository.lock().await;
                let listed = git::tests::run(&repo.project.repo, &["worktree", "list", "--porcelain"]);
                if listed.contains(place.dir.file_name().and_then(|n| n.to_str()).expect("a name")) {
                    return listed;
                }
                drop(held);
                tokio::task::yield_now().await;
            }
        };
        // The fork is polled first, so the waiter looks in the poll where the fork waits on git after letting go.
        let (forked, listed) = tokio::join!(biased; asked, waiter);
        forked.expect("the fork answers");
        assert!(listed.contains("locked initializing"), "{listed}");
    }

    // Two forks of one ended work, on two lines, use one place: the second begins only once the first has taken what
    // stood in away, and each runs in a whole checkout. Fails where the forks take turns by line, and the second runs
    // beside the first in its checkout. Under two hundred milliseconds.
    #[tokio::test]
    async fn the_forks_of_an_ended_work_stand_in_at_its_place_one_at_a_time_whatever_their_lines() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork, place) = ended_with_its_branch(&data);
        let mut other = fork.clone();
        let origin = other.origin.as_mut().expect("the origin");
        assert_eq!(origin.session, 0, "the line's first session");
        origin.line = "plan_reviewer".to_string();
        keep_fork_session_of(&data, other.work, "plan_reviewer");
        std::fs::write(data.join("hold"), "").expect("the gate is shut");
        let first = agents.inner.fork(&fork);
        let second = async {
            until_started(&data).await;
            std::fs::remove_file(data.join("args")).expect("the first one's arguments");
            let second = agents.inner.fork(&other);
            tokio::pin!(second);
            // Until the second waits for the turn at the work's place: the map of turns, this clone and the first's
            // guard hold it, and a fourth holder is one that waits.
            let at_place = agents.inner.place_lock(other.work);
            while Arc::strong_count(&at_place) < 4 {
                tokio::select! {
                    _ = &mut second => panic!("the second fork ran beside the first"),
                    () = tokio::time::sleep(std::time::Duration::from_millis(1)) => {}
                }
                assert!(
                    !data.join("args").exists(),
                    "the second fork's program ran beside the first's"
                );
            }
            std::fs::remove_file(data.join("hold")).expect("the gate is opened");
            second.await
        };
        let (first, second) = tokio::join!(first, second);
        first.expect("the first fork answers");
        second.expect("the second fork answers");
        let listed = std::fs::read_to_string(data.join("listed")).expect("what the program saw");
        assert!(listed.contains("greeting.txt"), "{listed}");
        assert!(!place.dir.exists(), "what stood in was taken away");
    }

    // A fork that ran and made no return says what it cost: what its two results say they spent, and the tokens of both
    // messages; and how many processes its program left running, which were stopped. One fork of a stand-in program: a
    // few tens of milliseconds, the leftover's ending on TERM a few more.
    #[tokio::test]
    async fn a_fork_that_ran_and_gave_no_answer_gives_what_it_cost() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let error = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"total_cost_usd":0.4,"model_usage_since_last_result":{"m":{"costUSD":0.2}},"usage":{"input_tokens":20,"cache_creation_input_tokens":0,"cache_read_input_tokens":9100,"output_tokens":20}}"#;
        write_program(
            &data,
            &[
                FORK_STREAM[0],
                FIRST_CALL,
                FORK_STREAM[3],
                FORK_STREAM[4],
                SECOND_CALL,
                error,
            ],
        );
        std::fs::write(data.join("leave"), "").expect("written");
        let failed = agents.inner.fork(&fork).await.expect_err("no answer");
        assert!(failed.why.starts_with("The fork wrote no answer: "), "{}", failed.why);
        assert_eq!(
            failed.diagnostic.attempt,
            ForkAttempt::Started(ForkProgress {
                end: ForkEnd::ProgramError,
                question_calls: Some(true),
                problem: None,
            })
        );
        assert_eq!(
            failed.took,
            Some(Took {
                usd_micros: 400_000,
                unpriced: false,
                uncounted: false,
                uncached_tokens: 120,
                cache_written_tokens: Some(0),
                cache_written_long_tokens: Some(0),
                cached_tokens: 18_100,
                output_tokens: 30
            })
        );
        assert_eq!(failed.left, 1, "what the fork's program left is counted");
        // What it ran on is said with it, and read from the files it kept where the engine ends before it is recorded.
        let on = failed.on.as_deref().expect("what the fork ran on");
        assert_eq!(on.program, "claude");
        let left = fork_left_from(&fork, 1, Default::default());
        assert_eq!(agents.inner.fork_ran_as(&left).await.as_ref(), Some(on));
    }

    #[test]
    fn a_paid_fork_and_a_retry_refused_before_start_keep_both_reasons_and_the_first_spend() {
        let took = Took {
            usd_micros: 200_000,
            unpriced: true,
            uncounted: false,
            uncached_tokens: 12,
            cache_written_tokens: Some(5),
            cache_written_long_tokens: None,
            cached_tokens: 8,
            output_tokens: 2,
        };
        let first = ForkFailed {
            why: "The program reached its usage limit.".to_string(),
            diagnostic: Box::new(ForkDiagnostic::started(ForkProgress {
                end: ForkEnd::ProgramError,
                question_calls: Some(true),
                problem: Some(ForkProblem::Reported(Failure::UsageLimit)),
            })),
            took: Some(took),
            left: 2,
            on: Some(Box::new(work::RanAs {
                program: "claude".to_string(),
                model: "m".to_string(),
                account: Some("work".to_string()),
            })),
        };
        let first_on = first.on.clone();
        let first_attempt = first.diagnostic.attempt.clone();
        let second = ForkFailed::before_start("Cannot prepare the credential.", ForkPreparation::CredentialUnavailable);
        let second_attempt = second.diagnostic.attempt.clone();
        let Err(result) = after_failed_fork(first, Err(second.into())) else {
            panic!("the retry did not start");
        };
        assert_eq!(result.failed.diagnostic.earlier, Some(first_attempt));
        assert_eq!(result.failed.diagnostic.attempt, second_attempt);
        assert_eq!(result.failed.took, Some(took));
        assert_eq!(result.failed.left, 2);
        assert_eq!(
            result.failed.on, first_on,
            "the retry started no program, so the first's is the last"
        );
    }

    // The program's error text is kept for the command line, while the tool receives the typed cause. One fork
    // of the stand-in command line exercises its actual Claude reader and the nonempty-text branch.
    #[tokio::test]
    async fn a_fork_with_error_text_keeps_the_text_and_reports_the_program_error() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let error = r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"The service could not answer.","api_error_status":529,"total_cost_usd":0.0,"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0}}"#;
        let question = r#"{"type":"user","message":{"content":"Why?"},"parent_tool_use_id":null}"#;
        write_program(&data, &[FORK_STREAM[0], FORK_STREAM[3], question, error]);
        let result = agents
            .inner
            .fork(&fork)
            .await
            .expect("the program gave text for the command line");
        assert_eq!(result.answer, None);
        assert_eq!(result.text, "The service could not answer.");
        assert_eq!(
            result.diagnostic.attempt,
            ForkAttempt::Started(ForkProgress {
                end: ForkEnd::ProgramError,
                question_calls: Some(false),
                problem: Some(ForkProblem::Reported(Failure::Unavailable)),
            })
        );
        assert_eq!(
            std::fs::read_to_string(result.kept).expect("the kept answer"),
            result.text
        );
    }

    // A fork whose request is given up is stopped while its program runs, and gives what the lines of its stream it had
    // taken cost, as a failure that says so, its call priced by the reports of the work it was asked in, which price the
    // model of the call at three millionths of a dollar a token and a tenth of that for one read from the cache; the
    // stream was kept as it came, line by line, before the fork ended; and the fork's first start was said to the loop,
    // with its number, before its program was started. The stand-in program prints a call and waits, as a program whose
    // request was given up does. Fails where a fork cannot be stopped: it waits its thirty seconds, and the test is held
    // to a few; or where the call is not priced by the work's reports, which leaves its cost not known. One fork of a
    // stand-in program: a few tens of milliseconds, the program's ending on TERM a few more.
    #[tokio::test]
    async fn a_fork_whose_request_is_given_up_is_stopped_and_gives_what_the_lines_it_took_cost() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        write_program(&data, &[FORK_STREAM[0], FIRST_CALL]);
        std::fs::write(data.join("hang"), "").expect("written");
        let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
        let (cut_by, cut) = tokio::sync::watch::channel(false);
        let (fork, prices) = fork_inputs(&agents, &fork, &with_reports(fork_records()));
        let fork = Fork {
            teller: service::ForkTeller::new(WorkNumber(3), to),
            cut,
            ..fork
        };
        let base = kept::base(&data, WorkNumber(3), RunId(7), 1);
        let name = base.file_name().expect("a name").to_string_lossy().to_string();
        let kept_stream = base.with_file_name(format!("{name}.fork.1.stream.jsonl"));
        // Answers what the fork says of its beginning, and keeps it.
        let loop_says = async {
            let service::Message::ForkBegins {
                run, round, n, reply, ..
            } = said.recv().await.expect("the fork begins")
            else {
                panic!("the fork said something else");
            };
            assert!(!kept_stream.exists() || std::fs::read_to_string(&kept_stream).unwrap().is_empty());
            // default: the fork waits for the reply, which is given here.
            let _ = reply.send(Ok(prices));
            (run, round, n)
        };
        let giving_up = async {
            // The two lines are kept as they come, with the program still waiting.
            while std::fs::read_to_string(&kept_stream).map_or(0, |text| text.lines().count()) < 2 {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            cut_by.send(true).expect("the fork is waiting to be cut");
        };
        let (asked, began, ()) = tokio::time::timeout(std::time::Duration::from_secs(20), async {
            tokio::join!(agents.inner.fork(&fork), loop_says, giving_up)
        })
        .await
        .expect("the fork was stopped");
        assert_eq!(began, (RunId(7), 1, 1));
        let failed = asked.expect_err("the fork was stopped");
        assert!(failed.why.contains("stopped before it ended"), "{}", failed.why);
        let took = failed.took.expect("what its call cost");
        assert_eq!(
            (took.uncached_tokens, took.cached_tokens, took.output_tokens),
            (100, 9000, 10)
        );
        // A hundred tokens sent and ten that came back, at five times the price of one sent, and nine thousand read.
        assert_eq!(
            (took.usd_micros, took.unpriced),
            (3 * (100 + 5 * 10) + 9000 * 3 / 10, false)
        );
    }

    // What a fork the engine ended on took is what the streams of its starts say, each kept as it came: the stream of a
    // fork that began and was stopped where the first of its two messages was answered gives that message's call; the
    // calls its hook appended for it that the stream did not take in are taken in; a start of it that ran again under
    // another account is counted with the first, and the fork before it is none of it; and what was not begun takes
    // nothing. Fails where a fork's stream is not read from where the engine ended, or only one of its starts is.
    // Milliseconds, nothing run.
    #[tokio::test]
    async fn a_fork_the_engine_ended_on_took_what_the_streams_of_its_starts_say() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let base = kept::base(&data, WorkNumber(3), RunId(7), 1);
        let name = base.file_name().expect("a name").to_string_lossy().to_string();
        std::fs::create_dir_all(base.parent().expect("a directory")).expect("made");
        let at = |n: usize, what: &str| base.with_file_name(format!("{name}.fork.{n}.{what}"));
        let left = fork_left_from(&fork, 2, Default::default());
        // None of the starts of fork 2 was begun: nothing.
        assert_eq!(agents.inner.fork_spent(&left).await, Took::NOTHING);
        // Its first start was stopped after the first message's call.
        std::fs::write(at(2, "message.md"), "Why?").unwrap();
        std::fs::write(at(2, "stream.jsonl"), format!("{}\n{FIRST_CALL}\n", FORK_STREAM[0])).unwrap();
        // Its second start, under another account, was stopped after the second message's call, which the hook appended
        // and the stream did not take in.
        std::fs::write(at(3, "message.md"), "Why?").unwrap();
        std::fs::write(at(3, "stream.jsonl"), format!("{}\n", FORK_STREAM[0])).unwrap();
        std::fs::write(at(3, "calls"), format!("{SECOND_CALL}\n")).unwrap();
        // The starts are numbered one after another, so that fork 2 counts the starts from its number on, and ends where a
        // number has none: the fork before it, 1, is none of it.
        std::fs::write(at(1, "message.md"), "Before?").unwrap();
        std::fs::write(at(1, "stream.jsonl"), format!("{}\n{SECOND_CALL}\n", FORK_STREAM[0])).unwrap();
        let took = agents.inner.fork_spent(&left).await;
        assert_eq!(
            (took.uncached_tokens, took.cached_tokens, took.output_tokens),
            (100 + 20, 9000 + 9100, 10 + 20)
        );
    }

    #[tokio::test]
    async fn recovery_keeps_the_streams_of_two_forks_of_one_round_apart() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let base = kept::base(&data, fork.work, fork.run, fork.round);
        let name = base.file_name().expect("a name").to_string_lossy();
        std::fs::create_dir_all(base.parent().expect("a directory")).expect("made");
        let third = SECOND_CALL
            .replace("\"input_tokens\":20", "\"input_tokens\":30")
            .replace("9100", "9200")
            .replace("\"output_tokens\":20", "\"output_tokens\":30");
        for (n, call) in [(1, FIRST_CALL), (2, SECOND_CALL), (3, third.as_str())] {
            let at = |what: &str| base.with_file_name(format!("{name}.fork.{n}.{what}"));
            std::fs::write(at("message.md"), "Why?").expect("a message");
            std::fs::write(at("stream.jsonl"), format!("{}\n{call}\n", FORK_STREAM[0])).expect("a stream");
        }

        let reports = with_reports(fork_records());
        let (early, prices) = fork_inputs(&agents, &fork, &reports);
        let early = ForkLeft {
            next_file: Some(3),
            ..fork_left_from(&early, 1, prices)
        };
        let mut doubled = reports;
        for round in [1, 2] {
            let key = (RunId(8), round);
            let mut spent = doubled.spent.remove(&key).expect("a report");
            spent.took.usd_micros *= 2;
            doubled.spent.insert(key, spent);
        }
        let (late, prices) = fork_inputs(&agents, &fork, &doubled);
        let late = fork_left_from(&late, 3, prices);
        let first = agents.inner.fork_spent(&early).await;
        let second = agents.inner.fork_spent(&late).await;
        let check = |took: Took, cost, fresh, cached, output| {
            assert_eq!((took.usd_micros, took.unpriced), (cost, false));
            assert_eq!(
                (
                    took.uncached_tokens,
                    took.cache_written_tokens,
                    took.cached_tokens,
                    took.output_tokens
                ),
                (fresh, Some(0), cached, output)
            );
        };
        check(first, 6_240, 120, 18_100, 30);
        check(second, 6_600, 30, 9_200, 30);
        check(plus(first, second), 12_840, 150, 27_300, 60);
    }

    // A fork the engine ended on, of a round no record of its work says the program of, is not known to have taken what its
    // streams say: the streams are not read as the first registered program reads them. The same streams, read for a work
    // that recorded the round's program, are counted. Fails where the program is taken from anywhere but the record of the
    // round. Milliseconds, nothing run.
    #[tokio::test]
    async fn a_fork_the_engine_ended_on_of_a_round_that_recorded_no_program_is_not_known_to_have_taken_what_its_stream_says()
     {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let base = kept::base(&data, WorkNumber(3), RunId(7), 1);
        let name = base.file_name().expect("a name").to_string_lossy().to_string();
        std::fs::create_dir_all(base.parent().expect("a directory")).expect("made");
        let at = |what: &str| base.with_file_name(format!("{name}.fork.1.{what}"));
        std::fs::write(at("message.md"), "Why?").unwrap();
        std::fs::write(at("stream.jsonl"), format!("{}\n{FIRST_CALL}\n", FORK_STREAM[0])).unwrap();
        let left = fork_left_from(&fork, 1, Default::default());
        let none = agents
            .inner
            .fork_spent(&ForkLeft {
                program: None,
                ..left.clone()
            })
            .await;
        assert_eq!(none, Took::not_known());
        let recorded = agents.inner.fork_spent(&left).await;
        assert_eq!(
            (recorded.uncached_tokens, recorded.cached_tokens, recorded.output_tokens),
            (100, 9000, 10)
        );
    }

    // What a fork the engine ended on took is priced as a fork's calls are, by the prices the reports of the work it was
    // asked in tell of the model of each call, and its cost is not known where the work's reports tell none: the same
    // stream, read for a work that reported an uncached round and a keep-warm ping of the model, costs
    // 3 * (100 + 5 * 10) + 0.3 * 9000 millionths of a dollar. With only the uncached report the price is unknown. Fails
    // where the stream is read at no prices, or at prices of the work by another reading. Milliseconds, nothing run.
    #[tokio::test]
    async fn a_fork_the_engine_ended_on_is_priced_by_the_reports_of_its_work_and_not_known_where_it_has_none() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let base = kept::base(&data, WorkNumber(3), RunId(7), 1);
        let name = base.file_name().expect("a name").to_string_lossy().to_string();
        std::fs::create_dir_all(base.parent().expect("a directory")).expect("made");
        let at = |what: &str| base.with_file_name(format!("{name}.fork.1.{what}"));
        std::fs::write(at("message.md"), "Why?").unwrap();
        std::fs::write(at("stream.jsonl"), format!("{}\n{FIRST_CALL}\n", FORK_STREAM[0])).unwrap();
        let left = |kept: Work| {
            let (fork, prices) = fork_inputs(&agents, &fork, &kept);
            fork_left_from(&fork, 1, prices)
        };
        let mut reports = with_reports(fork_records());
        let spent = reports.spent.remove(&(RunId(8), 2)).expect("the cache read report");
        let unknown = agents.inner.fork_spent(&left(reports.clone())).await;
        assert_eq!((unknown.usd_micros, unknown.unpriced), (0, true));
        reports.pinged.push(work::Pinged {
            at: Seq(30),
            line: "engineer".to_string(),
            session: 1,
            spent,
            failed: None,
            on: None,
        });
        let priced = agents.inner.fork_spent(&left(reports)).await;
        assert_eq!(
            (priced.uncached_tokens, priced.cached_tokens, priced.output_tokens),
            (100, 9000, 10)
        );
        assert_eq!(
            (priced.usd_micros, priced.unpriced),
            (3 * (100 + 5 * 10) + 9000 * 3 / 10, false)
        );
    }

    // A fork asked again under the account in use, as its session's was at its limit, says it began once, with the number
    // of its first start, whose files it keeps beside its second's; what the engine ended on is what both starts took.
    // Fails where the second start says it begins again, which the work would keep as a fork of its own and record
    // again as the engine started, or where only the first start's stream is read. One fork of a stand-in program asked
    // twice: a few tens of milliseconds.
    #[tokio::test]
    async fn a_fork_asked_again_under_another_account_says_it_began_once_and_both_its_starts_are_what_it_took() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let limit = [
            r#"{"type":"system","subtype":"init","claude_code_version":"9.9.9"}"#,
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1795129200,"rateLimitType":"seven_day"}}"#,
            r#"{"type":"result","subtype":"success","is_error":true,"api_error":"usage_limit_reached","result":"You have hit your weekly limit","total_cost_usd":0,"model_usage_since_last_result":{},"usage":{"input_tokens":0,"cache_read_input_tokens":0,"cache_creation_input_tokens":0,"output_tokens":0}}"#,
        ];
        let printed =
            |stream: &[&str]| -> String { stream.iter().map(|line| format!("printf '%s\\n' '{line}'\n")).collect() };
        let question = FORK_STREAM[5].replace(
            r#""total_cost_usd":0.5,"model_usage_since_last_result":{"m":{"costUSD":0.3}},"#,
            "",
        );
        let script = format!(
            "#!/bin/sh\ncat > /dev/null\nif [ \"$CLAUDE_CODE_OAUTH_TOKEN\" = 'sk-ant-oat01-home' ]; then\n{0}exit 1\nfi\n{1}",
            printed(&limit),
            printed(&[FORK_STREAM[0], FORK_STREAM[3], SECOND_CALL, &question]),
        );
        std::fs::write(data.join("program.sh"), script).expect("written");
        let mut kept = fork_records();
        kept.ran[0].on.account = Some("home".to_string());
        let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
        let (fork, prices) = fork_inputs(&agents, &fork, &with_reports(kept));
        let fork = Fork {
            teller: service::ForkTeller::new(WorkNumber(3), to),
            ..fork
        };
        let fork = with_fork_accounts(fork, default_fork_accounts(), None);
        let asked = agents.inner.fork(&fork);
        tokio::pin!(asked);
        let mut begun = Vec::new();
        let forked = loop {
            tokio::select! {
                forked = &mut asked => break forked,
                Some(message) = said.recv() => {
                    let service::Message::ForkBegins { run, round, n, reply, .. } = message else {
                        panic!("the fork said something else");
                    };
                    // default: the fork waits for the reply, which is given here.
                    let _ = reply.send(Ok(prices.clone()));
                    begun.push((run, round, n));
                }
            }
        };
        let forked = forked.expect("asked again");
        assert_eq!(begun, [(RunId(7), 1, 1)], "said once, at the number of its first start");
        let base = kept::base(&data, WorkNumber(3), RunId(7), 1);
        let name = base.file_name().expect("a name").to_string_lossy().to_string();
        let at = |n: usize, what: &str| base.with_file_name(format!("{name}.fork.{n}.{what}"));
        assert!(at(1, "stream.jsonl").exists() && at(2, "stream.jsonl").exists());
        assert!(!at(3, "message.md").exists(), "two starts");
        let left = fork_left_from(&fork, 1, prices);
        let took = agents.inner.fork_spent(&left).await;
        assert_eq!(
            (took.uncached_tokens, took.cached_tokens, took.output_tokens),
            (120, 18_100, 30),
            "the second start's reported first message and unreported question"
        );
        assert_eq!((took.usd_micros, took.unpriced), (203_090, false));
        assert_eq!(forked.took, took);
        assert_eq!(forked.instead, Some(Instead::AtLimit("home".to_string())));
        // What it ran on is the last start's, under the account in use, as recovery reads it too.
        assert_ne!(forked.account, "home");
        let on = forked.on.as_ref().expect("what the fork ran on");
        assert_eq!(on.account.as_deref(), Some(forked.account.as_str()));
        assert_eq!(agents.inner.fork_ran_as(&left).await.as_ref(), Some(on));
    }

    // A fork whose question's result holds no return and no words says why with the sentence of the words beside the
    // flows, which ends in a stop: the reason is one sentence with one stop, not the sentence's stop and the fork's own.
    // One fork of a stand-in program: a few tens of milliseconds.
    #[tokio::test]
    async fn a_fork_that_wrote_no_answer_says_why_in_one_sentence_with_one_stop() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let no_return = r#"{"type":"result","subtype":"success","is_error":false,"total_cost_usd":0.5,"usage":{"input_tokens":20,"cache_creation_input_tokens":0,"cache_read_input_tokens":9100,"output_tokens":20}}"#;
        write_program(
            &data,
            &[
                FORK_STREAM[0],
                FIRST_CALL,
                FORK_STREAM[3],
                FORK_STREAM[4],
                SECOND_CALL,
                no_return,
            ],
        );
        let failed = agents.inner.fork(&fork).await.expect_err("no answer");
        assert!(failed.why.starts_with("The fork wrote no answer: "), "{}", failed.why);
        assert!(failed.why.ends_with("structured return."), "{}", failed.why);
        assert!(!failed.why.contains(".."), "{}", failed.why);
    }

    /// The work of the fork tests whose session went on past run 7's round, which the fork asks of: run 7's round ran
    /// in two tries, the first finding the session lost, and ended at 6, at a thousand seconds; two keep-warm pings
    /// followed, at 7 and 8, then run 8's round, on the same line in the same session, from 11, at four thousand
    /// seconds, to 12, at nine thousand. The streams of run 7's tries are kept in this directory: the first's is empty,
    /// the second's names the session's messages, the last of its own `u-1`, a tool's result, and a subagent's after
    /// it. Gives the work and the base of the round's files.
    fn went_on_past(data: &Path, number: WorkNumber) -> (Work, PathBuf) {
        let mut work = Work::default();
        for (run, at) in [(7, 1), (8, 9)] {
            work.records.push_started(decide::Started {
                run: RunId(run),
                cell: "R2".into(),
                at: Seq(at),
                because: Vec::new(),
                basis: Default::default(),
            });
            work.records.push_rounds(Began {
                run: RunId(run),
                at: Seq(at + 1),
            });
        }
        let ran = |at, run, attempt| work::Ran {
            at: Seq(at),
            run: RunId(run),
            round: 1,
            attempt,
            on: sonnet(),
        };
        work.ran.extend([ran(3, 7, 1), ran(5, 7, 2), ran(11, 8, 1)]);
        let reopened = |at, why| work::Session {
            at: Seq(at),
            line: "engineer".to_string(),
            why,
        };
        work.sessions.push(reopened(4, Why::Lost));
        let ended = |run, at| Returned {
            run: RunId(run),
            at: Seq(at),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        };
        work.records.extend_returned([ended(7, 6), ended(8, 12)]);
        let spent = |usd_micros, context_tokens| Spent {
            took: Took {
                usd_micros,
                ..Took::NOTHING
            },
            context_tokens,
            ..Spent::NOTHING
        };
        work.spent.insert((RunId(7), 1), spent(100_000, Some(4_000)));
        work.spent.insert((RunId(8), 1), spent(200_000, Some(9_000)));
        for at in [7, 8] {
            work.pinged.push(work::Pinged {
                at: Seq(at),
                line: "engineer".to_string(),
                session: 0,
                spent: spent(10_000, None),
                failed: None,
                on: None,
            });
        }
        let moment = |from, at| work::Moment {
            from: Seq(from),
            at: work::Time(at),
            launch: None,
            applied: None,
        };
        work.moments = [
            (1, 1_000_000),
            (7, 2_000_000),
            (8, 3_000_000),
            (11, 4_000_000),
            (12, 9_000_000),
        ]
        .into_iter()
        .map(|(from, at)| moment(from, at))
        .collect();
        // The first try's stream is empty; the second's names the session's messages, the last of its own a tool's
        // result, and a subagent's after it.
        let base = kept::base(data, number, RunId(7), 1);
        std::fs::create_dir_all(base.parent().expect("a directory")).expect("made");
        let named = [
            r#"{"type":"system","subtype":"init","claude_code_version":"9.9.9"}"#,
            r#"{"type":"assistant","uuid":"a-1","parent_tool_use_id":null,"message":{}}"#,
            r#"{"type":"user","uuid":"u-1","parent_tool_use_id":null,"message":{}}"#,
            r#"{"type":"assistant","uuid":"sub-1","parent_tool_use_id":"toolu_9","message":{}}"#,
            r#"{"type":"result","subtype":"success","uuid":"r-1"}"#,
        ]
        .join("\n");
        for (n, stream) in [(1, ""), (2, named.as_str())] {
            std::fs::write(kept::at(&base, n).0, "Do the task.\n").expect("told");
            std::fs::write(kept::stream_at(&base, n), stream).expect("streamed");
        }
        (work, base)
    }

    #[tokio::test]
    async fn a_fork_of_a_program_named_session_with_no_reported_id_is_refused() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (settings, registered) = settings_with_codex();
        let mut project = settings.projects["example"].clone();
        project.repo = data.join("repo");
        let (agents, fork) = forking_with(&data, project, settings, registered);
        let mut work = fork_records();
        work.ran[0].on.program = "codex".to_string();
        work.ran[0].on.model = "gpt-6.1-terra".to_string();
        let mut accounts = accounts(&[("work", AccountAct::Added), ("work", AccountAct::Taken)]);
        accounts[0].program = Some("codex".to_string());
        let tool = &repo_flows::beside().tools["fork"];
        for id in [None, Some("")] {
            if let Some(id) = id {
                work.said_sessions.push(work::SaidSession {
                    at: Seq(4),
                    run: fork.run,
                    round: fork.round,
                    attempt: 1,
                    id: id.to_string(),
                });
            }
            let asked = with_fork_accounts(fork_with_records(&agents, &fork, &work), accounts.clone(), None);
            assert_eq!(
                asked
                    .origin
                    .as_ref()
                    .expect("the historical session")
                    .session_id
                    .as_deref(),
                id
            );
            let failed = agents
                .inner
                .fork(&asked)
                .await
                .expect_err("the session has no usable ID");
            assert_eq!(
                failed.why,
                "The agents' program did not report an ID for the requested session."
            );
            assert_eq!(
                failed.diagnostic.attempt,
                ForkAttempt::NotStarted(ForkPreparation::SessionIdUnavailable)
            );
            assert!(failed.took.is_none());
            assert_eq!(
                service::fork_tool_result(tool, "found", &Ok(Err(failed))),
                "The fork's program did not start. The program did not report a usable session ID."
            );
        }
    }

    #[tokio::test]
    async fn a_fork_of_an_earlier_codex_round_gives_the_reason_it_cannot_start() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (settings, registered) = settings_with_codex();
        let mut project = settings.projects["example"].clone();
        project.repo = data.join("repo");
        let (agents, mut fork) = forking_with(&data, project, settings, registered);
        let (mut work, _) = went_on_past(&data, WorkNumber(3));
        for tried in &mut work.ran {
            tried.on.program = "codex".to_string();
            tried.on.model = "gpt-6.1-terra".to_string();
            tried.on.account = Some("work".to_string());
        }
        work.said_sessions.push(work::SaidSession {
            at: Seq(12),
            run: RunId(8),
            round: 1,
            attempt: 1,
            id: "codex-session".to_string(),
        });
        assert!(
            !work::sessions::wrote_into(&work, RunId(8), 1),
            "delivery is unconfirmed"
        );
        let mut records = accounts(&[("work", AccountAct::Added), ("work", AccountAct::Taken)]);
        records[0].program = Some("codex".to_string());
        fork = with_fork_accounts(fork, records, None);

        async fn check(agents: &Agents, fork: &Fork, work: &Work) -> (ForkFailed, u64) {
            // Bring up the records' index before counting what the fork reads.
            assert_eq!(work.records.round_place(RunId(7), 1), Some(Seq(2)));
            let asked = fork_with_records(agents, fork, work);
            let before = decide::entries_read();
            let failed = agents
                .inner
                .fork(&asked)
                .await
                .expect_err("Codex cannot fork at the earlier round");
            (failed, decide::entries_read() - before)
        }

        let (failed, read) = check(&agents, &fork, &work).await;
        assert_eq!(
            failed.why,
            "The engine recorded a later attempt for the same session after run 7 round 1. \
             The agents' program codex can fork only at the session's end, which is round 1 of run 8."
        );
        assert!(failed.took.is_none(), "the fork never started");
        assert_eq!(
            failed.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::EarlierRoundUnsupported {
                program: "codex".to_string(),
                run: RunId(7),
                round: 1,
                last: (RunId(8), 1),
                last_refused: None,
            })
        );
        let asked = fork_with_records(&agents, &fork, &work);
        let previewed = agents
            .inner
            .preview(&asked, &Default::default())
            .await
            .expect_err("a preview refuses as the fork does");
        assert_eq!(previewed, failed);
        for (state, said) in [
            (LastRefusal::UnderWay, "That round is under way"),
            (LastRefusal::Flagged, "safety check flagged that round"),
        ] {
            let mut asked = asked.clone();
            asked.origin.as_mut().expect("the origin").last_refused = Some(state);
            let failed = agents.inner.fork(&asked).await.expect_err("cannot fork earlier");
            assert!(
                failed.why.contains(said) && failed.why.ends_with("so no round of the session can be forked now."),
                "{}",
                failed.why
            );
        }
        // A message of a later round is refused the same way: it begins at the round before, which Codex cannot.
        let words = context::resend::Words::read(
            include_str!("../../../flow/agents/message/given.toml"),
            include_str!("../../../flow/agents/message/results.toml"),
        )
        .expect("the flow's words read");
        let resend = service::ForkResend {
            run: RunId(7),
            round: 2,
            words: Some(words),
            replacements: Vec::new(),
            model: "gpt-6.1-terra".to_string(),
            effort: None,
        };
        let again = Fork {
            resend: Some(resend),
            ..fork.clone()
        };
        let (failed, _) = check(&agents, &again, &work).await;
        assert!(matches!(
            failed.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::EarlierRoundUnsupported { .. })
        ));

        work.sessions.push(work::Session {
            at: Seq(13),
            line: "engineer".to_string(),
            why: Why::Architect,
        });
        let on = work.ran.last().expect("the session ran").on.clone();
        for (run, at) in (9..25).zip((14..).step_by(4)) {
            let run = RunId(run);
            work.records.push_started(decide::Started {
                run,
                cell: "R2".into(),
                at: Seq(at),
                because: Vec::new(),
                basis: Default::default(),
            });
            work.records.push_rounds(Began { run, at: Seq(at + 1) });
            work.ran.push(work::Ran {
                at: Seq(at + 2),
                run,
                round: 1,
                attempt: 1,
                on: on.clone(),
            });
            work.records.push_returned(Returned {
                run,
                at: Seq(at + 3),
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            });
        }

        let (with_later_session, read_with_later_session) = check(&agents, &fork, &work).await;
        assert_eq!(with_later_session.why, failed.why);
        assert_eq!(
            read_with_later_session, read,
            "the later session's records are not read"
        );
        let last = Fork { run: RunId(8), ..fork };
        let asked = fork_with_records(&agents, &last, &work);
        let _busy = agents
            .inner
            .lock(asked.work, "engineer")
            .try_lock_owned()
            .expect("the line lock");
        let stopped = agents.inner.fork(&asked).await.expect_err("the session's line is busy");
        assert_eq!(
            stopped.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::SessionBusy)
        );
    }

    #[tokio::test]
    async fn a_successful_fork_tool_keeps_the_later_rounds_unread_through_each_stage() {
        use store::Storage;

        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, repo, fixture) = forking(&data);
        let mut stream = FORK_STREAM;
        let last = stream[5].replace(
            r#""observations":["The task reads two ways."]"#,
            r#""outputs":{"found":"The task reads two ways."}"#,
        );
        stream[5] = &last;
        write_program(&data, &stream);

        let (flow, beside) = engineer();
        let number = WorkNumber(1);
        let (mut work, _) = went_on_past(&data, number);
        let later_rounds = 64;
        let later_run = RunId(8);
        for round in 2..=later_rounds {
            let at = 20 + 4 * round as u64;
            work.records.push_rounds(Began {
                run: later_run,
                at: Seq(at),
            });
            work.ran.push(work::Ran {
                run: later_run,
                round,
                attempt: 1,
                at: Seq(at + 1),
                on: sonnet(),
            });
            work.records.push_returned(Returned {
                run: later_run,
                at: Seq(at + 2),
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            });
        }
        for (run, at) in [(fixture.run, 300), (later_run, 301)] {
            work.records.push_abandoned(decide::Abandoned {
                run,
                at: Seq(at),
                guarded: false,
                why: None,
            });
        }
        work.records.push_cancels(Seq(302));

        work.added_on("earlier".to_string());
        let mut store = store::Store::in_memory().expect("the store");
        store
            .keep_flow(&store::KeptFlow {
                version: "earlier".to_string(),
                name: flow.name.clone(),
                files: BTreeMap::new(),
                outline: flow::Outline::of(&flow).to_json(),
            })
            .expect("the outline is kept");
        let first = store::First {
            title: fixture.item.title.clone(),
            level: None,
            project: fixture.item.project.clone(),
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        let (_, stored) = store
            .add(&first, &flow.name, work::Time(0), &work, Default::default())
            .expect("the work is kept");
        assert_eq!(number, stored);
        let now = work::Time(10_000_000);
        let (mut driver, _) = driver::Driver::open(
            Box::new(store),
            vec![flow],
            [("example".to_string(), 1)].into(),
            None,
            now,
            driver::Launch::new("test", &["claude"]),
        )
        .expect("the driver opens");
        driver.add_account(now, "work", "claude").expect("the account is added");
        driver.take_account(now, "work").expect("the account is in use");
        keep_fork_session(&data, number);
        let place = git::place(&data, &git::tag(&Uuid::nil()), number);
        git::tests::run(&repo.project.repo, &["branch", &place.branch]);

        let rounds_read = driver::history::LaterRounds::entries_read;
        let before = rounds_read();
        let request = service::fork_of(
            &driver,
            (number, fixture.run, Some(1)),
            (fixture.question, fixture.into),
            (
                service::ForkTeller::to_none(number, Default::default()),
                tokio::sync::watch::channel(false).1,
            ),
        )
        .expect("the work exists")
        .expect("the tool's request is prepared");
        let origin = request.origin.as_ref().expect("the round has a session");
        assert_eq!(origin.first_later, Some(Seq(11)), "run 8 began in the same session");
        let prepared = rounds_read();
        let forked = agents
            .inner
            .fork(&request)
            .await
            .expect("the stand-in answers the fork");
        let carried = rounds_read();
        let said = service::fork_tool_result(&beside.tools["fork"], "found", &Ok(Ok(forked)));
        let replied = rounds_read();

        assert!(said.starts_with("found:\nThe task reads two ways."), "{said}");
        assert_eq!(
            [prepared - before, carried - prepared, replied - carried],
            [0, 0, 0],
            "omitted rounds read while preparing, carrying, and replying"
        );
    }

    #[tokio::test]
    async fn a_fork_of_a_round_its_session_went_on_past_begins_at_that_rounds_last_message() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let (work, base) = went_on_past(&data, WorkNumber(3));
        let reopened = |at, why| work::Session {
            at: Seq(at),
            line: "engineer".to_string(),
            why,
        };
        let asked = |work: &Work| fork_with_records(&agents, &fork, work);
        let request = asked(&work);
        let before = decide::entries_read();
        let forked = agents.inner.fork(&request).await.expect("the fork is asked");
        assert_eq!(
            decide::entries_read(),
            before,
            "the carrier leaves the later rounds to its caller"
        );
        let args = std::fs::read_to_string(data.join("args")).expect("its arguments");
        let args: Vec<&str> = args.lines().collect();
        assert_eq!(args[args.len() - 3..], ["--fork-session", "--resume-session-at", "u-1"]);
        // It held what the round asked of ended with and names that round; it cost
        // what its two messages' results say, whatever the later round and the pings cost.
        assert_eq!(forked.held, Some(4_000));
        // Its first call's whole prompt is what its stream tells of the stand-in's first call: 100 fresh and 9,000 read.
        assert_eq!(
            (forked.read, forked.first_context, forked.compacted_first),
            (Some(9_000), Some(9_100), false)
        );
        assert_eq!(forked.round, (RunId(7), 1));
        assert_eq!(forked.took.usd_micros, 500_000);
        // The first ping, at two thousand seconds, read what the round left from the cache, and the cache kept it an
        // hour after; the second read the first's.
        assert_eq!(forked.expired, Some(73));
        // With no ping, the next round's start read it, at four thousand seconds.
        let mut unpinged = work.clone();
        unpinged.pinged.clear();
        let forked = agents.inner.fork(&asked(&unpinged)).await.expect("asked with no ping");
        assert_eq!(forked.expired, Some(40));
        // A preview finds the same, and starts no program and writes nothing: the arguments of the last program stay
        // and no file is added.
        let written = || {
            std::fs::read_dir(base.parent().expect("a directory"))
                .expect("read")
                .count()
        };
        let (before, args) = (written(), std::fs::read(data.join("args")).expect("its arguments"));
        std::fs::remove_file(data.join("args")).expect("removed");
        let previewed = agents
            .inner
            .preview(&asked(&unpinged), &Default::default())
            .await
            .expect("previewed");
        assert_eq!(
            (previewed.round, previewed.held, previewed.cache),
            ((RunId(7), 1), Some(4_000), PreviewCache::Expired(40))
        );
        assert!(
            previewed.blocks.iter().any(|block| block == "found"),
            "{:?}",
            previewed.blocks
        );
        assert_eq!(written(), before);
        assert!(!data.join("args").exists(), "no program was started");
        assert_eq!(previewed.estimate, None, "no report gives a price");
        // With prices: the high figure alone once the cache let the session go, a low and a high one while it holds it,
        // or where the fork runs under another account that a fork since may have written it for.
        let (_, priced) = fork_inputs(&agents, &fork, &with_reports(fork_records()));
        let figures = |asked: Fork| {
            let (agents, priced) = (&agents, &priced);
            async move {
                let previewed = agents.inner.preview(&asked, priced).await.expect("previewed");
                let (low, high) = previewed.estimate.expect("priced");
                (previewed.cache, (low, high))
            }
        };
        let (cache, expired) = figures(asked(&unpinged)).await;
        assert_eq!(cache, PreviewCache::Expired(40));
        let mut fresh = unpinged.clone();
        fresh.moments = (unpinged.moments.iter())
            .map(|moment| work::Moment {
                at: work::Time(9_000_000),
                ..moment.clone()
            })
            .collect::<Vec<_>>()
            .into();
        // It is said to hold it only where the fork runs under the account the session ran under.
        for ran in fresh.ran.iter_mut() {
            ran.on.account = Some("work".to_string());
        }
        let ran_under_it = with_fork_accounts(asked(&fresh), default_fork_accounts(), None);
        let (cache, held) = figures(ran_under_it).await;
        assert_eq!(cache, PreviewCache::Alive);
        // While the cache holds the session the figures are a low and a higher one; once it let it go, the higher alone.
        assert!(held.0 < held.1, "{held:?}");
        let high = (held.1, held.1);
        assert_eq!(expired, high);
        let mut under_home = unpinged.clone();
        for ran in under_home.ran.iter_mut() {
            ran.on.account = Some("home".to_string());
        }
        let removed = accounts(&[
            ("home", AccountAct::Added),
            ("work", AccountAct::Added),
            ("work", AccountAct::Taken),
            ("home", AccountAct::Removed),
        ]);
        let gone = with_fork_accounts(asked(&under_home), removed.clone(), None);
        let cache = PreviewCache::Removed("home".to_string());
        assert_eq!(figures(gone).await, (cache.clone(), high));
        std::fs::write(data.join("args"), args).expect("put back");
        // A fork of the session since may have read the prompt anew: it is not said to have expired.
        let mut since = unpinged.clone();
        since.moments.push(work::Moment {
            from: Seq(50),
            at: work::Time(9_000_000),
            launch: None,
            applied: None,
        });
        since.forked.push(work::Forked {
            at: Seq(50),
            run: RunId(7),
            round: 1,
            took: Took::NOTHING,
            payer: None,
            reading: None,
            on: None,
        });
        let previewed = agents
            .inner
            .preview(&asked(&since), &Default::default())
            .await
            .expect("previewed");
        assert_eq!(previewed.cache, PreviewCache::Unknown);
        assert_eq!(figures(asked(&since)).await, (PreviewCache::Unknown, held));
        under_home.moments = since.moments.clone();
        under_home.forked = since.forked.clone();
        let gone = with_fork_accounts(asked(&under_home), removed, None);
        assert_eq!(figures(gone).await, (cache, held));
        // A next round's start after the cache let it go read nothing of it: it was let go an hour after the round's
        // end.
        unpinged.moments[3].at = work::Time(6_000_000);
        let forked = agents
            .inner
            .fork(&asked(&unpinged))
            .await
            .expect("asked with a later round late");
        assert_eq!(forked.expired, Some(90));
        // A fork that cannot begin at the round's end is refused before anything is written, and takes no number.
        let kept = |n: usize, what: &str| {
            let name = base.file_name().expect("a name").to_string_lossy().to_string();
            base.with_file_name(format!("{name}.fork.{n}.{what}"))
        };
        assert!(kept(3, "message.md").is_file());
        let mut refused = Vec::new();
        let mut lost = work.clone();
        lost.sessions.push(reopened(11, Why::Lost));
        let previewed = agents
            .inner
            .preview(&asked(&lost), &Default::default())
            .await
            .expect_err("refused");
        let lost = agents.inner.fork(&asked(&lost)).await.expect_err("refused");
        assert_eq!(previewed, lost, "a preview refuses as the fork does");
        assert_eq!(
            lost.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::SessionLost)
        );
        refused.push(lost.why);
        std::fs::write(kept::stream_at(&base, 2), "{\"type\":\"result\"}\n").expect("named nothing");
        let nameless = agents.inner.fork(&asked(&work)).await.expect_err("refused");
        assert_eq!(
            nameless.diagnostic.attempt,
            ForkAttempt::NotStarted(ForkPreparation::NoMessage)
        );
        refused.push(nameless.why);
        assert_eq!(
            refused,
            [
                "The session was begun again after run 7 round 1, the agents' program having lost it: no fork can begin \
                 at that round's end.",
                "The session went on past the round, and no stream of the round's tries names a message of it: no fork \
                 can begin at its end.",
            ]
        );
        std::fs::remove_file(kept::stream_at(&base, 2)).expect("removed");
        std::fs::create_dir(kept::stream_at(&base, 2)).expect("made unreadable");
        let unreadable = agents.inner.fork(&asked(&work)).await.expect_err("refused").why;
        assert!(
            unreadable.starts_with("The round's stream 7-1.stream.2.jsonl cannot be read: "),
            "{unreadable}"
        );
        for what in ["message.md", "again.md"] {
            assert!(!kept(4, what).exists(), "{what}");
        }
    }

    // A fork of a round whose session the program compacted after it begins at that round's last message as any fork of
    // a session that went on does, and holds the round's own context: the
    // program keeps the session's messages in its file and sends a fork the session as it stood at that message
    // (`research/fork-before-compaction.md`). Fails where the compaction is refused, as it was, or where the fork is
    // given the session's end. Tens of milliseconds.
    #[tokio::test]
    async fn a_fork_of_a_round_its_session_was_compacted_after_begins_at_that_rounds_last_message() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let (mut work, _) = went_on_past(&data, WorkNumber(3));
        // Compacted at 11, where run 8's round begins, after the round asked of ended at 6.
        work.sessions.push(work::Session {
            at: Seq(11),
            line: "engineer".to_string(),
            why: Why::Compacted,
        });
        let asked = fork_with_records(&agents, &fork, &work);
        let forked = agents.inner.fork(&asked).await.expect("the fork is asked");
        let args = std::fs::read_to_string(data.join("args")).expect("its arguments");
        let args: Vec<&str> = args.lines().collect();
        assert_eq!(args[args.len() - 3..], ["--fork-session", "--resume-session-at", "u-1"]);
        assert_eq!(forked.held, Some(4_000));
        assert_eq!(forked.round, (RunId(7), 1));
    }

    // A fork says that its program compacted the session before the fork's first call where its stream tells the
    // compaction before that call, and not where it tells it after: the fork went on in a summary only in the first
    // case, and its first prompt is as the stream tells it either way. Fails where the carrier does not give the
    // stream's reading to the fork's result, or gives any compaction of the stream as the one before the first call.
    // Tens of milliseconds.
    #[tokio::test]
    async fn a_fork_is_told_to_have_compacted_only_where_its_stream_tells_it_before_the_first_call() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let (work, _) = went_on_past(&data, WorkNumber(3));
        let asked = fork_with_records(&agents, &fork, &work);
        // The line the program prints as it compacts the session, as `carry_base`'s fixture has it.
        let compacted = r#"{"type":"system","subtype":"compact_boundary","uuid":"d364ad84"}"#;
        let [start, usage, first, result, second, last] = FORK_STREAM;
        write_program(&data, &[start, usage, compacted, first, result, second, last]);
        let before = agents
            .inner
            .fork(&asked)
            .await
            .expect("asked, compacted before the first call");
        assert_eq!(
            (before.read, before.first_context, before.compacted_first),
            (Some(9_000), Some(9_100), true)
        );
        write_program(&data, &[start, usage, first, compacted, result, second, last]);
        let after = agents
            .inner
            .fork(&asked)
            .await
            .expect("asked, compacted after the first call");
        assert_eq!(
            (after.read, after.first_context, after.compacted_first),
            (Some(9_000), Some(9_100), false)
        );
    }

    /// Waits until the stand-in program has been started and has written its arguments, which it does before it
    /// waits for the file `hold` to be taken away.
    async fn until_started(data: &Path) {
        let args = data.join("args");
        tokio::time::timeout(std::time::Duration::from_secs(20), async {
            while !args.exists() {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the program was started");
    }

    /// The streams of run 7's only round, the last message of its own `u-1`, kept in this directory, with its
    /// worktree there: the work of the fork tests that has not ended and whose session went on past nothing.
    fn named_round(data: &Path) -> PathBuf {
        let base = kept::base(data, WorkNumber(3), RunId(7), 1);
        std::fs::create_dir_all(base.parent().expect("a directory")).expect("made");
        let named = [
            r#"{"type":"system","subtype":"init","claude_code_version":"9.9.9"}"#,
            r#"{"type":"assistant","uuid":"a-1","parent_tool_use_id":null,"message":{}}"#,
            r#"{"type":"user","uuid":"u-1","parent_tool_use_id":null,"message":{}}"#,
            r#"{"type":"result","subtype":"success","uuid":"r-1"}"#,
        ]
        .join("\n");
        std::fs::write(kept::at(&base, 1).0, "Do the task.\n").expect("told");
        std::fs::write(kept::stream_at(&base, 1), named).expect("streamed");
        base
    }

    /// The `--resume-session-at` the stand-in program was given, where it was given one.
    fn begun_at(data: &Path) -> Option<String> {
        let args = std::fs::read_to_string(data.join("args")).expect("its arguments");
        let args: Vec<&str> = args.lines().collect();
        let at = args.iter().position(|a| *a == "--resume-session-at")?;
        args.get(at + 1).map(|a| a.to_string())
    }

    // A fork of a work that has not ended whose session went on past nothing begins at the asked round's last message,
    // and holds nothing of the line while its program runs: the line's lock can be taken then, as a round or a
    // keep-warm ping takes it, and the fork's own lock cannot, as another fork of the line would take it. Fails where
    // it begins at the session's end, or holds the line to its end, which the program, held at a gate, shows. Tens of
    // milliseconds.
    #[tokio::test]
    async fn a_fork_of_a_work_that_has_not_ended_begins_at_the_rounds_last_message_and_holds_no_line_while_it_runs() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        named_round(&data);
        assert!(!fork.ended);
        std::fs::write(data.join("hold"), "").expect("the gate is shut");
        let inner = agents.inner.clone();
        let running = tokio::spawn(async move { inner.fork(&fork).await });
        until_started(&data).await;
        let line = agents.inner.lock(WorkNumber(3), "engineer");
        assert!(
            line.try_lock().is_ok(),
            "a round or a ping of the line can run beside the fork"
        );
        let forks = agents.inner.fork_lock(WorkNumber(3), "engineer");
        assert!(forks.try_lock().is_err(), "another fork of the line waits for it");
        std::fs::remove_file(data.join("hold")).expect("the gate is opened");
        running.await.expect("the task").expect("the fork answers");
        assert_eq!(begun_at(&data).as_deref(), Some("u-1"));
        assert!(forks.try_lock().is_ok(), "the fork's turn is let go at its end");
    }

    // A fork of a work whose session went on past the round, a round of the line being under way, runs all the same: it
    // begins at the asked round's last message, and the line's lock, which that round holds, is no concern of it.
    // Fails where it is refused for the round under way. Tens of milliseconds.
    #[tokio::test]
    async fn a_fork_beside_a_round_under_way_that_the_session_went_on_to_begins_at_the_asked_rounds_last_message() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let (work, _) = went_on_past(&data, WorkNumber(3));
        let line = agents.inner.lock(WorkNumber(3), "engineer");
        let _round = line.lock().await;
        let asked = fork_with_records(&agents, &fork, &work);
        agents
            .inner
            .fork(&asked)
            .await
            .expect("the fork is asked beside the round");
        assert_eq!(begun_at(&data).as_deref(), Some("u-1"));
    }

    // A fork that can begin only at the session's end is refused where a round of the line is under way, naming the
    // line, and holds the line where it runs: here the stream names no message, so that the fork of a work that has not
    // ended has none to begin at. Fails where it runs beside the round, or lets the line go at once. Tens of
    // milliseconds.
    #[tokio::test]
    async fn a_fork_that_begins_at_the_sessions_end_holds_the_line_and_is_refused_where_a_round_is_under_way() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let line = agents.inner.lock(WorkNumber(3), "engineer");
        let round = line.clone().lock_owned().await;
        let refused = agents.inner.fork(&fork).await.expect_err("a fork beside a round");
        assert!(refused.why.contains("line engineer"), "{}", refused.why);
        assert!(refused.why.contains("under way"), "{}", refused.why);
        assert!(!data.join("args").exists(), "no program was started");
        drop(round);
        std::fs::write(data.join("hold"), "").expect("the gate is shut");
        let inner = agents.inner.clone();
        let running = tokio::spawn(async move { inner.fork(&fork).await });
        until_started(&data).await;
        assert!(
            line.try_lock().is_err(),
            "the fork holds the line while its program runs"
        );
        std::fs::remove_file(data.join("hold")).expect("the gate is opened");
        running.await.expect("the task").expect("the fork answers");
        assert!(line.try_lock().is_ok(), "and lets it go at its end");
        assert_eq!(begun_at(&data), None);
    }

    // The forks of one round asked together run one after another, each taking a number of its own and keeping its own
    // files and answer, where without the order both took the first number and wrote the same files, or the second was
    // refused. A fork given up while it waits for its turn begins nothing and takes no number. Fails where the second
    // fork runs beside the first, is refused, takes the same number, or still begins after it was given up. Tens of
    // milliseconds.
    #[tokio::test]
    async fn the_forks_of_one_line_run_one_after_another_each_with_a_number_of_its_own() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let base = named_round(&data);
        let kept = |n: usize, what: &str| {
            let name = base.file_name().expect("a name").to_string_lossy().to_string();
            base.with_file_name(format!("{name}.fork.{n}.{what}"))
        };
        std::fs::write(data.join("hold"), "").expect("the gate is shut");
        let spawn = |fork: Fork| {
            let inner = agents.inner.clone();
            tokio::spawn(async move { inner.fork(&fork).await })
        };
        let first = spawn(fork.clone());
        until_started(&data).await;
        let (cut_by, cut) = tokio::sync::watch::channel(false);
        let given_up = spawn(Fork { cut, ..fork.clone() });
        let second = spawn(fork.clone());
        // Neither waiting fork has begun: the first holds the turn, and the number 2 is not taken.
        tokio::time::sleep(std::time::Duration::from_millis(40)).await;
        assert!(kept(1, "message.md").is_file());
        assert!(!kept(2, "message.md").exists(), "a fork that waits takes no number");
        cut_by.send_replace(true);
        // The fork given up is cut while it waits, not once the fork before it has ended, which waits for the gate.
        let refused = tokio::time::timeout(std::time::Duration::from_secs(5), given_up)
            .await
            .expect("a fork given up is answered while it waits")
            .expect("the task")
            .expect_err("given up");
        assert!(refused.why.contains("given up before its turn"), "{}", refused.why);
        std::fs::remove_file(data.join("hold")).expect("the gate is opened");
        first.await.expect("the task").expect("the first fork answers");
        second.await.expect("the task").expect("the second fork answers");
        for n in [1, 2] {
            assert!(kept(n, "message.md").is_file(), "{n}");
            assert!(kept(n, "answer").is_file(), "{n}");
        }
        assert!(!kept(3, "message.md").exists(), "the fork given up took no number");
    }

    /// The carrier of the engineer's flow's rounds, its data in this directory, and R2's first round of run 7 of work
    /// 3, as its `give` keeps it, the work as kept being this one.
    fn given_round_of(dir: &Path, kept: Work) -> (Agents, Round) {
        given_round_where(dir, kept, Ok(()), Arc::new(SystemClock))
    }

    /// As [`given_round_of`], where the project is held for this reason when it is `Err`, and the clock is this one.
    fn given_round_where(dir: &Path, kept: Work, project: Result<(), &str>, clock: Arc<dyn Clock>) -> (Agents, Round) {
        let settings = Settings::read(include_str!("../install.sample.toml"), &programs()).expect("the sample reads");
        let project_settings = settings.projects["example"].clone();
        let (flow, beside) = engineer();
        let declaration = declared(&beside);
        let of = Of::new(
            &settings,
            project_settings,
            beside,
            declaration,
            "refs/heads/main".to_string(),
        );
        let held = project.map(|()| of).map_err(str::to_string);
        let projects = [("example".to_string(), held)].into();
        let in_use = Programs::new(programs());
        // The token of the account the rounds run under.
        let tokens = service::KeptTokens::new();
        service::Tokens::keep(&tokens, "work", &Token::new("sk-ant-oat01-work".to_string())).expect("kept");
        let agents = Agents::with_clock(
            settings,
            in_use,
            dir.to_path_buf(),
            Uuid::nil(),
            projects,
            Arc::new(tokens),
            clock,
        );
        let first = store::First {
            title: "Greet the user".to_string(),
            level: None,
            project: Some("example".to_string()),
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        let r2 = (flow.cells.iter())
            .find(|c| c.id.as_str() == "R2")
            .expect("the flow has R2")
            .clone();
        let round = Round {
            work: WorkNumber(3),
            cell: r2,
            flow: Arc::new(flow),
            run: RunId(7),
            number: 1,
            given: work::Given::Task,
            item: store::Item::new(store::ItemNumber(1), work::Time(0), first, Vec::new()),
            kept: Arc::new(kept),
            lines: Default::default(),
            known_tests: Default::default(),
            ahead: Default::default(),
            account: Some(service::Account {
                addition: None,
                name: "work".to_string(),
                kind: store::AccountKind::Token,
                program: "claude".to_string(),
            }),
            named_items: Default::default(),
            project_notice: None,
        };
        let key = (round.work, round.run, round.number);
        (agents.inner.said.lock().unwrap()).insert(key, Arc::default());
        (agents, round)
    }

    // Rounds, pings and forks take their command from one place, apart from the check of an account: where the
    // installation keeps `OPENAI_BASE_URL` for the programs, Codex's setting of the address comes before the start's own
    // arguments, and where it does not, the command has the start's alone. Fails where that command is not given the
    // address, or is given one not kept. Nothing run.
    #[test]
    fn a_rounds_command_gives_codex_the_services_address_only_where_the_variable_is_kept() {
        for kept in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let (mut agents, round) = given_round_of(dir.path(), left_work());
            let inner = Arc::get_mut(&mut agents.inner).expect("the carrier is not shared yet");
            inner.engine = vec![("OPENAI_BASE_URL".to_string(), "http://127.0.0.1:1/v1".to_string())];
            if kept {
                let mut settings = (*inner.settings.get()).clone();
                settings.agents.env.push("OPENAI_BASE_URL".to_string());
                inner.settings.set(settings);
            }
            let using = Using {
                program: Arc::new(codex::Codex),
                command: "codex".to_string(),
                warm_minutes: 0,
            };
            let start = program::Start {
                args: vec!["exec".to_string()],
                stdin: Vec::new(),
                files: Vec::new(),
                messages: 1,
            };
            let command = inner.started(
                Purpose::Round(&using.command),
                &using,
                &start,
                dir.path(),
                &inner.of(&round.item).expect("the project is carried"),
                &Credential::Token(Token::new("made-up".to_string())),
                &dir.path().join("temp"),
                &[],
            );
            let temp = dir.path().join("temp");
            let set = command.as_std().get_envs().find(|(name, _)| *name == "TMPDIR");
            assert_eq!(
                set.and_then(|(_, value)| value),
                Some(temp.as_os_str()),
                "not the engine's"
            );
            let given: Vec<_> = command.as_std().get_args().collect();
            let expected: &[&str] = match kept {
                true => &["-c", "openai_base_url=\"http://127.0.0.1:1/v1\"", "exec"],
                false => &["exec"],
            };
            assert_eq!(given, expected, "kept: {kept}");
        }
    }

    /// What the owner said to the round at this version of the line's owner messages, as the engine tells it.
    fn telling_at(at: u64, said: &str) -> Telling {
        Telling {
            entry: format!("Message {at}, from owner to deep_researcher. Reply now.\n\n{said}"),
            block: "deep_researcher_owner_messages".into(),
            number: at,
            versions: vec![("deep_researcher_owner_messages".into(), Seq(at))],
            hurry: false,
        }
    }

    /// Where what is said to the round waits for its hook, its directory made as the round's message was kept in it.
    fn words_of(agents: &Agents, round: &Round) -> Words {
        let files = words(&agents.inner.kept(round));
        std::fs::create_dir_all(files.waiting.parent().expect("a directory")).unwrap();
        files
    }

    /// What waits for the round's hook, as the hook would print it into the session.
    fn waiting_for_hook(files: &Words) -> String {
        let read: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&files.waiting).expect("it waits for the hook")).unwrap();
        (read["hookSpecificOutput"]["additionalContext"].as_str())
            .expect("what the hook gives")
            .to_string()
    }

    /// The versions each message says reached the round.
    fn reached(told: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>) -> Vec<Vec<(BlockId, Seq)>> {
        std::iter::from_fn(|| told.try_recv().ok())
            .filter_map(|message| match message {
                service::Message::Happened {
                    event: engine::Event::SaidToRound { versions, .. },
                    ..
                } => Some(versions),
                _ => None,
            })
            .collect()
    }

    // An answer put into a round under way, to have it hand in what it has, names who answered, as a heading of the
    // answer does. Fails where the round is told the answer alone, or as the owner's where the architect gave it.
    #[tokio::test]
    async fn an_answer_put_into_a_round_under_way_names_who_answered() {
        let dir = tempfile::tempdir().unwrap();
        let block: BlockId = "r1_questions".into();
        let mut work = Work::default();
        work.records.push_answers(decide::Answered {
            question: "naming".to_string(),
            version: Seq(0),
            option: 2,
            why: None,
            at: Seq(1),
        });
        work.records.push_written(decide::Written {
            block: block.clone(),
            by: decide::Outsider::Outside,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
            at: Seq(2),
        });
        work.moments.push(work::Moment {
            from: Seq(1),
            at: work::Time(0),
            launch: None,
            applied: None,
        });
        work.acted.insert(
            Seq(1),
            work::Acted::by(work::Actor::Architect {
                project: "example".to_string(),
                work: 1,
                run: RunId(1),
                call: decide::HaltId(1),
            }),
        );
        let (agents, round) = given_round_of(dir.path(), work);
        let files = words_of(&agents, &round);
        let answer = Telling {
            entry: "`naming`, version 1, answered:\n- option 2, The full name: Longer".to_string(),
            block: block.clone(),
            number: 2,
            versions: vec![(block, Seq(2))],
            hurry: true,
        };
        agents.inner.tell(&round, answer).await;
        let told = waiting_for_hook(&files);
        let heading =
            "## `r1_questions`, version 2, written by the architect of `example`, said while this round is running\n\n";
        assert!(told.starts_with(heading), "{told}");
    }

    // What the owner says to a round under way is put where the round's hook gives it, in the words of `said`; what the
    // hook gave before a later telling is counted as given, what still waits for the hook as the round ends is taken
    // back and stays new to the cell, only what was given is said to have reached the round, and nothing is put once
    // the round has ended. Well under a second alone, files in a directory of its own, the hook's move made by hand
    // as its command makes it; no other test holds the carrier's account of what a round was told.
    #[tokio::test]
    async fn the_words_told_a_round_reach_it_only_where_its_hook_gave_them_before_it_ended() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), Work::default());
        let (_, beside) = engineer();
        let files = words_of(&agents, &round);
        agents.inner.tell(&round, telling_at(10, "Keep it to one table.")).await;
        assert_eq!(
            waiting_for_hook(&files),
            said(&beside, &telling_at(10, "Keep it to one table."), "")
        );
        // The hook gives it, moving it aside as its command does; then the owner says more, which waits.
        let delivered = PathBuf::from(format!("{}.1.json", files.given.display()));
        std::fs::rename(&files.waiting, &delivered).unwrap();
        agents.inner.tell(&round, telling_at(12, "And name the table.")).await;
        assert_eq!(
            waiting_for_hook(&files),
            said(&beside, &telling_at(12, "And name the table."), ""),
            "the later words wait for the hook, alone"
        );
        // The round's program ends before its hook gives the later words.
        let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
        let teller = RoundReply::new(round.work, round.run, to).teller();
        agents.inner.heard(&round, &teller).await;
        assert!(!files.waiting.exists(), "what waited is taken back");
        assert_eq!(
            reached(&mut told),
            [telling_at(10, "").versions],
            "only what the hook gave reached the round"
        );
        // Once the round has ended, nothing is put for its hook.
        agents.inner.tell(&round, telling_at(14, "Late words.")).await;
        assert!(!files.waiting.exists(), "nothing waits for a round that ended");
        agents.inner.heard(&round, &teller).await;
        assert!(told.try_recv().is_err(), "nothing more is said");
    }

    // Told twice with its hook giving nothing between, the round's one file holds both, the first taken back and given
    // before the later. Well under a second alone; no other test holds what waits for a hook told twice.
    #[tokio::test]
    async fn words_told_twice_before_the_hook_gives_wait_in_one_file_the_first_first() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), Work::default());
        let (_, beside) = engineer();
        let files = words_of(&agents, &round);
        agents.inner.tell(&round, telling_at(20, "Keep it short.")).await;
        agents.inner.tell(&round, telling_at(22, "Shorter still.")).await;
        let both = format!(
            "{}\n\n{}",
            said(&beside, &telling_at(20, "Keep it short."), ""),
            said(&beside, &telling_at(22, "Shorter still."), "")
        );
        assert_eq!(waiting_for_hook(&files), both);
    }

    // A round told twice whose hook gave nothing, the first words taken back into the one file with the later, ends
    // having been given neither: no version is said to have reached it. Well under a second alone; no other test holds
    // the account of words taken back.
    #[tokio::test]
    async fn a_round_that_ends_before_its_hook_gave_words_told_twice_is_given_neither() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), Work::default());
        let files = words_of(&agents, &round);
        agents.inner.tell(&round, telling_at(20, "Keep it short.")).await;
        agents.inner.tell(&round, telling_at(22, "Shorter still.")).await;
        let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
        let teller = RoundReply::new(round.work, round.run, to).teller();
        agents.inner.heard(&round, &teller).await;
        assert!(!files.waiting.exists(), "what waited is taken back");
        assert_eq!(
            reached(&mut told),
            Vec::<Vec<(BlockId, Seq)>>::new(),
            "the round was given none of it"
        );
    }

    // A keep-warm ping runs under the account it is handed out with, the one in use, which its session's last call ran
    // under: its program is given that account's token and the engine's directory, and what its stream says of the
    // account's usage is heard; what its program leaves running is stopped and counted, as a fork's is; handed out with
    // none, or under an account whose token cannot be given, it fails, saying so, its program not run. Three runs of a
    // stand-in program, two leaving a process that ends on TERM: a few tens of milliseconds; no other test holds a ping
    // or a fork whose program leaves something running.
    #[tokio::test]
    async fn a_ping_runs_under_the_account_it_is_handed_out_with_given_its_token() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let ping = |account: Option<&str>| Ping {
            work: fork.work,
            flow: Arc::new(engineer().0),
            line: "engineer".to_string(),
            session: 0,
            item: fork.item.clone(),
            kept: Arc::new(fork_records()),
            account: account.map(|name| service::Account {
                addition: None,
                name: name.to_string(),
                kind: store::AccountKind::Token,
                program: "claude".to_string(),
            }),
        };
        let given = || std::fs::read_to_string(data.join("token")).ok();
        let mut usage = Vec::new();
        let mut started = None;
        agents
            .inner
            .ping(&ping(Some("work")), &mut usage, &mut 0, &mut started)
            .await
            .expect("the ping ends");
        let started = started.expect("what the ping ran on");
        assert_eq!(
            (started.program.as_str(), started.account.as_deref()),
            ("claude", Some("work"))
        );
        assert_eq!(given().as_deref(), Some("sk-ant-oat01-work"));
        let profile = std::fs::read_to_string(data.join("directory")).expect("its directory");
        assert_eq!(profile, data.join("profile").display().to_string());
        // Under the engine's own home, never the owner's: where the owner's login of `gh` is not.
        assert_eq!(
            std::fs::read_to_string(data.join("home")).expect("its home"),
            data.join("home").display().to_string()
        );
        // Its `TMPDIR` is the work's own directory, there as it starts.
        let own = tools::work_dir(&data.join("temp"), &git::tag(&Uuid::nil()), fork.work);
        assert_eq!(
            std::fs::read_to_string(data.join("tmpdir")).expect("its `TMPDIR`, a directory as it started"),
            own.display().to_string()
        );
        // The ping is given the variable the flows give every agent's program, as a round is.
        assert_eq!(
            std::fs::read_to_string(data.join("protocol")).expect("what it was given"),
            "none"
        );
        assert!(
            matches!(&usage[..], [(_, driver::Said::Windows(windows))] if windows.len() == 1),
            "the week's window: {usage:?}"
        );
        let args = std::fs::read_to_string(data.join("args")).expect("its arguments");
        let session = session::session(Uuid::nil(), WorkNumber(3), "engineer", 0).to_string();
        assert!(args.lines().any(|a| a == session), "it goes on in the session: {args}");
        assert!(!args.contains("sk-ant"), "{args}");
        // Its program is told to compact the session at the installation's number of the level, as its round's is,
        // not at the most it takes, which a fork's is.
        assert_eq!(
            args.lines().skip_while(|a| *a != "--autocompact").nth(1),
            Some("500000"),
            "{args}"
        );
        // It goes on in the session itself, and is let use no tool but the return: a hook refuses every other, so that
        // beside the rounds of the work's other lines it changes nothing in their worktree.
        assert!(
            !args.lines().any(|a| a == "--fork-session"),
            "it forks the session: {args}"
        );
        let settings = (args.lines().skip_while(|a| *a != "--settings").nth(1)).expect("its settings");
        let hooks: serde_json::Value = serde_json::from_str(settings).expect("settings are JSON");
        assert_eq!(hooks["hooks"]["PreToolUse"][0]["matcher"], "*", "{settings}");
        assert_eq!(
            hooks["hooks"]["PreToolUse"][0]["hooks"][0]["command"],
            claude::start::refusal(),
            "{settings}"
        );
        // A program that leaves a process running in its group as it ends has it stopped, and counted for the ping's
        // reply to say; and a fork's, for its answer, which the service keeps with the work. The leftover's ending on
        // TERM adds a few milliseconds.
        std::fs::write(data.join("leave"), "").expect("written");
        let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
        let reply = service::PingReply::new(fork.work, "engineer".to_string(), 0, to);
        Rounds::ping(&agents, ping(Some("work")), reply);
        let mut events = Vec::new();
        while let Some(message) = said.recv().await {
            if let service::Message::Happened { event, .. } = message {
                let ended = matches!(event, engine::Event::Pinged { .. });
                events.push(event);
                if ended {
                    break;
                }
            }
        }
        let of = work::Left::Ping {
            line: "engineer".to_string(),
            session: 0,
        };
        let ended = |event: &engine::Event| matches!(event, engine::Event::Pinged { failed: None, .. });
        assert!(
            matches!(&events[..], [engine::Event::LeftBehind { of: told, processes: 1 }, end] if *told == of && ended(end)),
            "what the ping's program left is said before its end: {events:?}"
        );
        let left = std::fs::read_to_string(data.join("left")).expect("what it left");
        let running = std::process::Command::new("kill")
            .args(["-0", left.trim()])
            .stderr(std::process::Stdio::null())
            .status()
            .expect("kill runs")
            .success();
        let _ = std::process::Command::new("kill")
            .args(["-s", "KILL", left.trim()])
            .status();
        assert!(!running, "what the ping's program left runs on");
        let forked = agents.inner.fork(&fork).await.expect("the fork ends");
        assert_eq!(forked.left, 1, "what the fork's program left is counted");
        std::fs::remove_file(data.join("leave")).expect("taken away");
        std::fs::remove_file(data.join("token")).expect("taken away");
        let (why, _) =
            (agents.inner.ping(&ping(None), &mut Vec::new(), &mut 0, &mut None).await).expect_err("no account");
        assert_eq!(why, "No account is in use: choose one on the Settings view.");
        let (why, _) = (agents
            .inner
            .ping(&ping(Some("gone")), &mut Vec::new(), &mut 0, &mut None)
            .await)
            .expect_err("no token");
        assert!(
            why.starts_with("the token of the account gone could not be read: "),
            "{why}"
        );
        assert_eq!(given(), None, "its program is not run");
    }

    // The program of a session runs one at a time: a ping of a line, and a fork of its session, are refused while a round
    // or a ping of that line holds its lock, and a ping or a fork of a line beside it is not, for its session is
    // another's. One run of a stand-in program for each that goes on: a few tens of milliseconds.
    #[tokio::test]
    async fn a_ping_and_a_fork_are_refused_beside_their_own_lines_program_and_not_another_lines() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let ping = |line: &str| Ping {
            work: fork.work,
            flow: Arc::new(engineer().0),
            line: line.to_string(),
            session: 0,
            item: fork.item.clone(),
            kept: Arc::new(fork_records()),
            account: Some(service::Account {
                addition: None,
                name: "work".to_string(),
                kind: store::AccountKind::Token,
                program: "claude".to_string(),
            }),
        };
        // A round of another line of the work is under way: the engineer's session is pinged and forked beside it.
        let other = agents.inner.lock(fork.work, "review");
        let _beside = other.lock().await;
        agents
            .inner
            .ping(&ping("engineer"), &mut Vec::new(), &mut 0, &mut None)
            .await
            .expect("a ping beside another line's round");
        agents
            .inner
            .fork(&fork)
            .await
            .expect("a fork beside another line's round");
        // A round of the engineer's own line is under way: both are refused, the fork naming the line.
        let own = agents.inner.lock(fork.work, "engineer");
        let _round = own.lock().await;
        let (why, _) = (agents
            .inner
            .ping(&ping("engineer"), &mut Vec::new(), &mut 0, &mut None)
            .await)
            .expect_err("a ping beside its round");
        assert!(why.contains("under way"), "{why}");
        let refused = agents.inner.fork(&fork).await.expect_err("a fork beside its round").why;
        assert!(refused.contains("line engineer"), "{refused}");
        assert!(refused.contains("under way"), "{refused}");
    }

    // What comes before a session's messages names the account a call runs under, so that a miss after another is taken
    // says it, and leaves it out where none is in use. It holds neither the effort, which caused no miss, nor a digest
    // of the engine's own arguments, the program's own report of its tools being kept in its place.
    #[test]
    fn what_comes_before_the_messages_names_the_account_and_leaves_it_out_where_there_is_none() {
        let under = before_messages(&sonnet(), Some("work"), "system", "form");
        assert_eq!(under.get("account").map(String::as_str), Some("work"));
        let none = before_messages(&sonnet(), None, "system", "form");
        assert!(!none.contains_key("account"));
        assert_eq!(under.len(), none.len() + 1);
        for part in ["effort", "tools"] {
            assert!(!under.contains_key(part), "{part} is no part of what the engine says");
        }
    }

    // What the program says it gave the model, from its first line, is kept in the try's measures under names of their
    // own, in the order it gave it, so that a tool taken out of the list changes the digest, and an equal list does not.
    // The shape of work 23 run 15: the program's list lost WebFetch with the engine's arguments unchanged.
    #[test]
    fn what_the_program_says_it_gave_the_model_is_kept_in_the_measures_before_the_messages() {
        // The program's first partial message of a call of its own agent, which tells the call's prompt.
        const CALL: &str = r#"{"type":"stream_event","event":{"type":"message_start","message":{"usage":{"input_tokens":2,"cache_read_input_tokens":90,"cache_creation_input_tokens":8}}},"parent_tool_use_id":null}"#;
        let before_of = |init: serde_json::Value| {
            let claude: Arc<dyn program::Program> = Arc::new(claude::Claude);
            let mut stream = cli::Stream::of(&claude);
            stream.line(init.to_string().as_bytes());
            stream.line(CALL.as_bytes());
            measures(&stream, 10, BTreeMap::new(), false)
                .expect("the stream holds a call")
                .before
        };
        let init = |tools: &[&str], agents: &[&str]| {
            serde_json::json!({
                "type": "system", "subtype": "init", "claude_code_version": "2.1.327", "tools": tools, "agents": agents,
            })
        };
        let with = before_of(init(&["Bash", "WebFetch", "Write"], &["claude", "Plan"]));
        let same = before_of(init(&["Bash", "WebFetch", "Write"], &["claude", "Plan"]));
        let without = before_of(init(&["Bash", "Write"], &["claude", "Plan", "web-fetch"]));
        assert_eq!(with, same);
        assert_ne!(with["program_tools"], without["program_tools"]);
        assert_ne!(with["program_agents"], without["program_agents"]);
        assert_eq!(with["program"], "2.1.327");
        let reordered = before_of(init(&["WebFetch", "Bash", "Write"], &["claude", "Plan"]));
        assert_ne!(
            with["program_tools"], reordered["program_tools"],
            "the order is part of the prompt"
        );
        // A first line that names no tools says none: the parts are left out, not made of an empty list.
        let bare = before_of(serde_json::json!({
            "type": "system", "subtype": "init", "claude_code_version": "2.1.327",
        }));
        assert!(!bare.contains_key("program_tools") && !bare.contains_key("program_agents"));
    }

    // What a work spent on forks counts against its budget as a keep-warm ping's spend does: a round that took a dollar
    // ends a work over the sample's five-dollar budget where its forks cost six, and not where it has none. Two checks on
    // a carrier with no program run: a few milliseconds.
    #[test]
    fn the_budget_counts_what_the_work_spent_on_forks() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), Work::default());
        let spent = Spent {
            took: Took {
                usd_micros: 1_000_000,
                ..Took::NOTHING
            },
            ..Spent::NOTHING
        };
        assert_eq!(agents.inner.over_budget(&round, &spent), None);
        let mut kept = Work::default();
        kept.forked.push(work::Forked {
            payer: None,
            reading: None,
            at: Seq(3),
            run: RunId(7),
            round: 1,
            took: Took {
                usd_micros: 6_000_000,
                ..Took::NOTHING
            },
            on: None,
        });
        let round = Round {
            kept: Arc::new(kept),
            ..round
        };
        let said = agents
            .inner
            .over_budget(&round, &spent)
            .expect("the work is over its budget");
        assert!(said.contains("7.00"), "{said}");
    }

    // The budget a round is judged against at its end, the time after which the sessions that wait are sent a keep-warm
    // ping and the context at which a program compacts a session are what the settings last put in force give: a budget
    // lowered under what the work spent makes it over, a shorter time in the table of the program is the policy's, and
    // another point is the one it compacts at. Fails where the carrier keeps the settings it was made
    // with. A few milliseconds.
    #[test]
    fn the_budget_and_the_warming_of_sessions_are_what_the_settings_last_put_in_force_give() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), Work::default());
        let spent = Spent {
            took: Took {
                usd_micros: 1_000_000,
                ..Took::NOTHING
            },
            ..Spent::NOTHING
        };
        let after_ms = |agents: &Agents| agents.policy().expect("a policy").warm["claude"].after_ms;
        assert_eq!(agents.inner.over_budget(&round, &spent), None);
        let before = after_ms(&agents);
        let mut later = (*agents.settings()).clone();
        later.agents.work_budget_usd = Some(0.5);
        later
            .agents
            .programs
            .get_mut("claude")
            .expect("a table of claude")
            .warm_minutes = 30;
        let compacts_at = |agents: &Agents| agents.inner.compact_at(&claude::Claude, false, "1");
        assert_eq!(compacts_at(&agents), Ok(Some(500_000)));
        later
            .agents
            .programs
            .get_mut("claude")
            .expect("a table of claude")
            .compact_at
            .insert("1".to_string(), 600_000);
        agents.put_in_force(later, BTreeMap::new(), &BTreeSet::new());
        assert!(
            agents.inner.over_budget(&round, &spent).is_some(),
            "the lowered budget is the bar"
        );
        assert!(after_ms(&agents) < before, "the shorter time is the policy's");
        assert_eq!(
            compacts_at(&agents),
            Ok(Some(600_000)),
            "the point a program compacts at"
        );
    }

    // A round given to the carrier is carried out on the settings in force as it was given, whatever is put in force
    // while it is under way: the budget its end is judged against is the one it began with. The work has spent 4.50 of a
    // budget of 5.00, the budget is lowered to 1.00 after the round is given and before it runs, and the round fails of
    // the usage limit with its work not paused for that budget (the work waits all the same for the spend of the try
    // being priced by nothing the engine has, which says nothing of a budget). Fails where the task a round is given as
    // reads the settings in force when it runs, as the pause then names the bar of 1.00. Well under a second.
    #[tokio::test]
    async fn a_round_given_ends_judged_by_the_settings_it_was_given_and_not_those_put_in_force_after() {
        let refused = serde_json::json!({ "type": "assistant", "parent_tool_use_id": null, "error": "rate_limit",
            "api_error": "usage_limit_reached", "api_error_status": 429,
            "message": { "content": [{ "type": "text", "text": "You've hit your weekly limit · resets 11pm" }] } });
        let limit = serde_json::json!({ "type": "result", "subtype": "success", "is_error": true,
            "api_error_status": 429, "api_error": "usage_limit_reached", "terminal_reason": "api_error",
            "total_cost_usd": 0.0, "result": "You've hit your weekly limit · resets 11pm" });
        let mut kept = left_work();
        kept.spent.insert(
            (RunId(6), 2),
            Spent {
                took: Took {
                    usd_micros: 4_500_000,
                    ..Took::NOTHING
                },
                ..Spent::NOTHING
            },
        );
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), kept);
        left_by_an_engine(
            &agents,
            &round,
            &[INIT.to_string(), refused.to_string(), limit.to_string()],
            0,
        );
        let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
        agents.give(round.clone(), RoundReply::new(round.work, round.run, to));
        let mut lowered = (*agents.settings()).clone();
        lowered.agents.work_budget_usd = Some(1.0);
        agents.put_in_force(lowered, BTreeMap::new(), &BTreeSet::new());
        let mut paused: Vec<String> = Vec::new();
        let failed = heard_until(&mut heard, |message| match message {
            service::Message::Happened {
                event: engine::Event::Paused { why, .. },
                ..
            } => {
                paused.extend(why);
                None
            }
            service::Message::Happened {
                event: engine::Event::Failed { failure, why, .. },
                ..
            } => Some((failure, why)),
            _ => None,
        })
        .await;
        assert_eq!(failed.0, Failure::UsageLimit, "{}", failed.1);
        assert!(
            !paused.iter().any(|why| why.contains("1.00")),
            "the work was paused for a budget put in force after the round was given: {paused:?}"
        );
    }

    // A work whose flow never ends waits for nothing of its spend as its round ends: not over its budget and not for a
    // cost not known, each of which makes a work of the engineer's flow wait. Five checks on a carrier with no program
    // run: a few milliseconds.
    #[test]
    fn a_work_whose_flow_never_ends_waits_for_nothing_of_its_spend() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), Work::default());
        let costly = Spent {
            took: Took {
                usd_micros: 9_000_000,
                ..Took::NOTHING
            },
            ..Spent::NOTHING
        };
        assert!(agents.inner.to_wait(&round, &costly).is_some(), "over its budget");
        assert!(
            agents.inner.to_wait(&round, &Spent::not_known()).is_some(),
            "a cost not known"
        );
        // The same round on a flow none of whose cells ends a work.
        let mut endless = (*round.flow).clone();
        endless.flow = decide::Flow::new(vec![decide::Cell::new("keep")], Default::default(), Default::default())
            .expect("a flow of one cell");
        assert!(endless.flow.never_ends(), "no cell of it ends a work");
        let round = Round {
            flow: Arc::new(endless),
            ..round
        };
        assert_eq!(agents.inner.to_wait(&round, &costly), None);
        assert_eq!(agents.inner.to_wait(&round, &Spent::not_known()), None);
    }

    // A round whose tokens are not all known, its cost told and within its budget, waits for nothing: only a cost not
    // known makes a work wait. Fails where the two marks are one in the judgment.
    #[test]
    fn a_round_whose_tokens_are_not_all_known_and_whose_cost_is_waits_for_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), Work::default());
        let spent = Spent {
            took: Took {
                usd_micros: 1,
                uncounted: true,
                ..Took::NOTHING
            },
            ..Spent::NOTHING
        };
        assert_eq!(agents.inner.to_wait(&round, &spent), None);
    }

    // A ping whose calls file cannot be read says neither what it cost nor what tokens it took are all known, as the
    // calls it holds are not read. The program stands a directory where the file is. Fails where either mark is left
    // out. One run of a stand-in program.
    #[tokio::test]
    async fn a_ping_whose_calls_file_cannot_be_read_says_neither_its_cost_nor_its_tokens_are_all_known() {
        let dir = tempfile::tempdir().expect("a directory");
        let data = std::path::absolute(dir.path()).expect("absolute");
        let (agents, _repo, fork) = forking(&data);
        let calls = (kept::base(&data, fork.work, fork.run, fork.round))
            .with_file_name("ping-engineer-0")
            .with_extension("calls");
        let program = format!(
            "#!/bin/sh\ncat > /dev/null\nmkdir -p '{}'\nprintf '%s\\n' '{}' '{}'\n",
            calls.display(),
            FORK_STREAM[0],
            FORK_STREAM[3]
        );
        std::fs::write(data.join("program.sh"), program).expect("the stand-in stands a directory for the calls");
        let ping = Ping {
            work: fork.work,
            flow: Arc::new(engineer().0),
            line: "engineer".to_string(),
            session: 0,
            item: fork.item.clone(),
            kept: Arc::new(fork_records()),
            account: Some(service::Account {
                addition: None,
                name: "work".to_string(),
                kind: store::AccountKind::Token,
                program: "claude".to_string(),
            }),
        };
        let Err((why, spent)) = agents.inner.ping(&ping, &mut Vec::new(), &mut 0, &mut None).await else {
            panic!("the ping ends as if its calls were read");
        };
        assert!(why.starts_with(&calls.display().to_string()), "{why}");
        assert_eq!((spent.took.unpriced, spent.took.uncounted), (true, true));
    }

    /// A line of a stream: the program's first, which says it took its message in.
    const INIT: &str = r#"{"type":"system","subtype":"init","claude_code_version":"9.9.9"}"#;

    /// A line of a stream: the start of a call of the session's own agent, whose prompt was sent this fresh.
    fn start(fresh: u64) -> String {
        format!(
            r#"{{"type":"stream_event","event":{{"type":"message_start","message":{{"usage":{{"input_tokens":{fresh},"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}}}},"parent_tool_use_id":null}}"#
        )
    }

    /// A line of a stream: the whole message of a call of the session's own agent to Opus 5.5, of 100 tokens sent,
    /// 1,000 read from the cache and 10 back.
    fn called(id: u32) -> String {
        format!(
            r#"{{"type":"assistant","parent_tool_use_id":null,"message":{{"id":"msg_{id}","model":"claude-opus-5-5","usage":{{"input_tokens":100,"cache_creation_input_tokens":0,"cache_read_input_tokens":1000,"output_tokens":10}}}}}}"#
        )
    }

    /// A line of a stream: the program's result, which spent this much, in dollars, the session having cost $9.99 in all.
    fn result(spent: &str) -> String {
        format!(
            r#"{{"type":"result","subtype":"success","is_error":false,"total_cost_usd":9.99,"model_usage_since_last_result":{{"m":{{"costUSD":{spent}}}}},"usage":{{"input_tokens":10,"cache_creation_input_tokens":5,"cache_read_input_tokens":100,"output_tokens":20}},"structured_output":{{"outcome":{{}}}}}}"#
        )
    }

    /// A work whose run 7, of R2, began its first round at 5 and ran its first try at 6, after an earlier run of R2, 6,
    /// had ended a round that cost a cent.
    fn left_work() -> Work {
        let mut work = Work::default();
        let started = |run: u64, at: u64| decide::Started {
            run: RunId(run),
            cell: "R2".into(),
            at: Seq(at),
            because: Vec::new(),
            basis: BTreeMap::new(),
        };
        work.records.extend_started([started(6, 1), started(7, 4)]);
        work.records.extend_rounds([
            Began {
                at: Seq(2),
                run: RunId(6),
            },
            Began {
                at: Seq(5),
                run: RunId(7),
            },
        ]);
        work.records.push_returned(Returned {
            at: Seq(3),
            run: RunId(6),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        let spent = Spent {
            took: Took {
                usd_micros: 10_000,
                uncached_tokens: 100,
                ..Took::NOTHING
            },
            ..Spent::NOTHING
        };
        work.spent.insert((RunId(6), 1), spent);
        work.ran.push(work::Ran {
            at: Seq(6),
            run: RunId(7),
            round: 1,
            attempt: 1,
            on: RanOn {
                program: "claude".to_string(),
                level: "1".to_string(),
                model: "claude-opus-5-5".to_string(),
                effort: None,
                directory: None,
                account: None,
            },
        });
        work
    }

    /// The round's first try, as the process of the engine that gave it left it: what it was told, its stream as it
    /// kept it, and so many compactions marked; and the work's place.
    fn left_by_an_engine(agents: &Agents, round: &Round, stream: &[String], compactions: usize) {
        let base = agents.inner.kept(round);
        std::fs::create_dir_all(base.parent().expect("a directory")).unwrap();
        std::fs::write(kept::at(&base, 1).0, "# Is there a better way\n").unwrap();
        std::fs::write(kept::stream_at(&base, 1), format!("{}\n", stream.join("\n"))).unwrap();
        if compactions > 0 {
            std::fs::write(base.with_extension("compacted"), vec![b'.'; compactions]).unwrap();
        }
        let place = git::place(&agents.inner.data, &git::tag(&agents.inner.installation), round.work);
        std::fs::create_dir_all(place.dir).unwrap();
    }

    /// What the loop was told, by kind: the measures of each try, the compactions, and whether the service answered.
    fn told(told: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>) -> (Vec<usize>, usize, bool) {
        let (mut measured, mut compacted, mut answered) = (Vec::new(), 0, false);
        for message in std::iter::from_fn(|| told.try_recv().ok()) {
            match message {
                service::Message::Happened {
                    event: engine::Event::Measured { attempt, .. },
                    ..
                } => measured.push(attempt),
                service::Message::Happened {
                    event: engine::Event::Anew {
                        why: Why::Compacted, ..
                    },
                    ..
                } => compacted += 1,
                service::Message::Answered { .. } => answered = true,
                _ => {}
            }
        }
        (measured, compacted, answered)
    }

    /// The round carried out, with its teller's channel.
    async fn carried(
        agents: &Agents,
        round: &Round,
    ) -> (Carried, tokio::sync::mpsc::UnboundedReceiver<service::Message>) {
        let (to, told) = tokio::sync::mpsc::unbounded_channel();
        let teller = RoundReply::new(round.work, round.run, to).teller();
        let carried = (agents.inner)
            .carry(round, &teller, &mut Stop::never(), &mut None)
            .await
            .expect("the round is carried");
        (carried, told)
    }

    // A try whose engine told its compactions and measures, and ended before the round's end was recorded, is told only
    // what the records do not hold: here one of its two compactions and none of its measures; with none told, all of
    // it; and that the service answered it. Well under a second alone, nothing run; no other test holds what is told
    // of a left try once.
    #[tokio::test]
    async fn a_left_try_is_told_once_what_the_records_do_not_hold_of_it() {
        let stream = [INIT.to_string(), start(1_000), called(1)];
        let dir = tempfile::tempdir().unwrap();
        let mut kept = left_work();
        kept.sessions.push(work::Session {
            at: Seq(8),
            line: "engineer".to_string(),
            why: Why::Compacted,
        });
        kept.measured.push(work::Measured {
            at: Seq(9),
            run: RunId(7),
            round: 1,
            attempt: 1,
            measures: Measures::default(),
        });
        let (agents, round) = given_round_of(dir.path(), kept);
        left_by_an_engine(&agents, &round, &stream, 2);
        let (_, mut heard) = carried(&agents, &round).await;
        assert_eq!(told(&mut heard), (Vec::new(), 1, true));

        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), left_work());
        left_by_an_engine(&agents, &round, &stream, 2);
        let (carried, mut heard) = carried(&agents, &round).await;
        assert_eq!(told(&mut heard), (vec![1], 2, true));
        let Carried::Failed(_, failure, _, spent) = carried else {
            panic!("the round did not fail");
        };
        // No report of the work prices its call's model: what the call cost is not known, and said so, never nothing.
        assert_eq!(
            (failure, spent.took.usd_micros, spent.took.unpriced, spent.compactions),
            (Failure::Passing, 0, true, 2)
        );
    }

    // A left try takes in, after what it kept, each whole line its program's hook appended for a call that it did not
    // keep, as one appended after its engine ended, and keeps it with its stream; read again, it adds nothing. Here the
    // engine ended between a line and its newline, and the hook was cut off in the middle of a third call's line. A calls
    // file that cannot be read is why, not a stream short of the calls it holds. Fails where a left try reads no calls
    // file, takes in again a call it kept, or passes over a calls file it cannot read. Milliseconds, nothing run.
    #[tokio::test]
    async fn a_left_try_takes_in_once_each_call_its_hook_appended_that_it_did_not_keep() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("round");
        std::fs::write(kept::at(&base, 1).0, "# Is there a better way\n").unwrap();
        let printed = [INIT.to_string(), start(1_000), called(1)].join("\n");
        std::fs::write(kept::stream_at(&base, 1), &printed).unwrap();
        let hooked = format!("{}\n{}\n{}", called(1), called(2), called(3));
        std::fs::write(base.with_extension("calls"), hooked).unwrap();
        /// The left try's number and the tokens its calls gave back.
        async fn took(base: &Path) -> (usize, u64) {
            let (n, stream) = (left_try(base, &programs()).await).unwrap().expect("a left try");
            (n, stream.took().expect("calls").took.output_tokens)
        }
        assert_eq!(
            took(&base).await,
            (1, 20),
            "the call kept and the one appended after the engine ended"
        );
        let holds = format!("{printed}\n{}\n", called(2));
        assert_eq!(std::fs::read_to_string(kept::stream_at(&base, 1)).unwrap(), holds);
        assert_eq!(took(&base).await, (1, 20));
        assert_eq!(std::fs::read_to_string(kept::stream_at(&base, 1)).unwrap(), holds);
        let calls = base.with_extension("calls");
        std::fs::remove_file(&calls).unwrap();
        std::fs::create_dir(&calls).unwrap();
        match left_try(&base, &programs()).await {
            Err(kept::NoProgram::Unreadable(at, _)) => assert_eq!(at, calls),
            other => panic!(
                "a calls file that cannot be read is passed over: {:?}",
                other.map(|try_| try_.map(|t| t.0))
            ),
        }
    }

    // A left try whose stream is only a result saying that its session is not found, as version 2.1.327 prints it, was
    // refused, and is none: its round is given again and tries the session the other way. A result that is an error for
    // another reason is a left try. Well under a second alone; no other test holds a left try that was refused.
    #[tokio::test]
    async fn a_left_try_whose_result_says_only_that_its_session_is_not_found_is_given_again() {
        let failed = |said: &str| {
            serde_json::json!({ "type": "result", "subtype": "error_during_execution", "is_error": true,
                "num_turns": 0, "total_cost_usd": 0, "errors": [said] })
            .to_string()
        };
        let lost = failed("No conversation found with session ID: 00000000-0000-5000-8000-000000000001");
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), left_work());
        left_by_an_engine(&agents, &round, &[lost], 0);
        assert!(agents.inner.left(&round, None).await.expect("it is read").is_none());

        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), left_work());
        left_by_an_engine(&agents, &round, &[failed("Prompt is too long")], 0);
        assert!(agents.inner.left(&round, None).await.expect("it is read").is_some());
    }

    // A try an engine that ended left, which ran with an agents' program this build does not register, is not read:
    // the round fails with why, the program named. Fails where it is read by Claude's command line, the program of the
    // tries kept before tries kept their program, which takes the stream for one its program never began and gives the
    // round again. Well under a second alone, nothing run; no other test holds such a try.
    #[tokio::test]
    async fn a_left_try_no_registered_program_reads_fails_its_round_with_why() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), left_work());
        left_by_an_engine(&agents, &round, &[r#"{"session":"other-1"}"#.to_string()], 0);
        let entered = serde_json::json!({
            "on": { "program": "other", "level": "1", "model": "m", "effort": null, "directory": null, "account": null },
            "fills": [],
        });
        std::fs::write(kept::entered_at(&agents.inner.kept(&round), 1), entered.to_string()).unwrap();
        let Err(why) = agents.inner.left(&round, None).await else {
            panic!("the round is given no reason");
        };
        let unregistered = &agents.inner.program.unregistered;
        assert_eq!(why, flow::agents::fill(unregistered, &[("program", "other")]));
    }

    // A left try whose session kept a system prompt that cannot be read fails its round with why, the file named: it is
    // no part left out of the try's measures. Fails where the unreadable file is taken as none kept. Well under a
    // second alone; no other test gives a try a file of its session that cannot be read.
    #[tokio::test]
    async fn a_left_try_whose_session_kept_a_system_prompt_that_cannot_be_read_fails_its_round_with_why() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), left_work());
        left_by_an_engine(&agents, &round, &[INIT.to_string(), called(1)], 0);
        let line = round.cell.line.as_deref().expect("a line");
        let InSession { number, .. } = cli::in_session(&round.flow, &round.kept, line, round.run, round.number);
        let session = session::session(agents.inner.installation, round.work, line, number);
        // A directory where the file is read, which cannot be read as one.
        let at = system::kept_at(&agents.inner.data, session, system::Begun::System);
        std::fs::create_dir_all(&at).unwrap();
        let Err(why) = agents.inner.left(&round, None).await else {
            panic!("a system prompt that cannot be read left the try read");
        };
        assert!(why.contains(&at.display().to_string()), "{why}");
    }

    // What a stopped round's try took, where its try cannot be read, is not known, and is not nothing: the try is of a
    // program this build does not register. Well under a second alone; no other test stops a round whose try cannot
    // be read.
    #[tokio::test]
    async fn what_a_stopped_rounds_try_took_is_not_known_where_it_cannot_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), left_work());
        left_by_an_engine(&agents, &round, &[r#"{"session":"other-1"}"#.to_string()], 0);
        let entered = serde_json::json!({
            "on": { "program": "other", "level": "1", "model": "m", "effort": null, "directory": null, "account": null },
            "fills": [],
        });
        std::fs::write(kept::entered_at(&agents.inner.kept(&round), 1), entered.to_string()).unwrap();
        let spent = agents.inner.left_spent(&round, None).await;
        assert_eq!((spent.took.usd_micros, spent.took.unpriced), (0, true));
        // A round that left no try took nothing, and that is known.
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), left_work());
        let spent = agents.inner.left_spent(&round, None).await;
        assert_eq!((spent.took.usd_micros, spent.took.unpriced), (0, false));
    }

    // A work whose project's words are not there waits for the owner for a cost not known, and for a failure that took
    // it past its budget, each saying why the words are not there. Fails where the reason is empty or the project's
    // words are taken for empty ones. Well under a second alone; no other test holds a project with no words.
    #[tokio::test]
    async fn a_project_with_no_words_is_said_in_why_a_work_waits_for_the_owner() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_where(
            dir.path(),
            Work::default(),
            Err("the project example is held"),
            Arc::new(SystemClock),
        );
        let waits = agents
            .inner
            .to_wait(&round, &Spent::not_known())
            .expect("a cost not known waits");
        // Why the project is held, as the item is told of it.
        let not = match agents.inner.of(&round.item) {
            Err(not) => not,
            Ok(_) => panic!("the project is not held"),
        };
        assert!(not.contains("the project example is held"), "{not}");
        assert_eq!(waits, not);
        let failed = agents
            .inner
            .failed_and_over(&round, "the network failed", "it spent too much");
        let between = &round.flow.waits.paused.between;
        assert_eq!(failed, format!("the network failed.{between}it spent too much ({not})"));
    }

    // A stream kept before the start of each call was kept with it says what the calls cost and not their prompts: no
    // measures are said, rather than measures of no call, and the round still takes what the calls cost. Well under a
    // second alone; no other test holds a stream kept so.
    #[tokio::test]
    async fn a_left_stream_that_kept_no_start_of_its_calls_says_no_measures() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), left_work());
        left_by_an_engine(&agents, &round, &[INIT.to_string(), called(1)], 0);
        let (carried, mut heard) = carried(&agents, &round).await;
        assert_eq!(told(&mut heard).0, Vec::<usize>::new());
        let Carried::Failed(_, _, _, spent) = carried else {
            panic!("the round did not fail");
        };
        assert_eq!(
            (spent.took.usd_micros, spent.took.unpriced),
            (0, true),
            "no report prices its call's model"
        );
    }

    // A round stopped after the process of the engine that gave it ended takes what the try that process left took,
    // and tells its measures, so that the session is known to hold its message. Well under a second alone; no other
    // test holds the stop of a left try.
    #[tokio::test]
    async fn a_round_stopped_after_its_engine_ended_takes_what_its_left_try_took() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), left_work());
        left_by_an_engine(&agents, &round, &[INIT.to_string(), start(1_000), called(1)], 0);
        let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let reply = RoundReply::new(round.work, round.run, to);
        agents.stop(round, reply);
        let mut measured = false;
        let spent = loop {
            let message = tokio::time::timeout(std::time::Duration::from_secs(10), heard.recv())
                .await
                .expect("the round ends")
                .expect("the channel is open");
            match message {
                service::Message::Happened {
                    event: engine::Event::Measured { .. },
                    ..
                } => measured = true,
                service::Message::Happened {
                    event: engine::Event::Returned { spent, .. },
                    ..
                } => break spent,
                _ => {}
            }
        };
        assert!(measured, "its measures are told");
        assert_eq!(
            (spent.took.usd_micros, spent.took.unpriced),
            (0, true),
            "no report prices its call's model"
        );
    }

    // A round of a line of tests stopped with no carrying of it here has what it committed beside the tests looked for
    // and its restore kept before the round ends; a cancelled work's round has nothing asked of it. The test answers
    // that the restore is not kept, so that the branch stays as it is: putting files back is the restore's own tests.
    // Fails where the stop asks for no restore, or a cancel asks for one. The harness cannot stop a round of a work
    // that goes on, so no other test holds the stop of one.
    #[tokio::test]
    async fn a_stopped_round_of_a_line_of_tests_takes_back_what_it_committed_unless_its_work_is_cancelled() {
        use crate::git::tests::{Repo, commit, run};
        let dir = tempfile::tempdir().unwrap();
        let repo = Repo::new("true");
        let place = git::place(dir.path(), &git::tag(&Uuid::nil()), WorkNumber(3));
        let worktree = place.dir.display().to_string();
        run(
            &repo.project.repo,
            &["worktree", "add", "-q", "-b", &place.branch, &worktree, "main"],
        );
        let began = run(&place.dir, &["rev-parse", "HEAD"]);
        commit(&place.dir, "beside.txt", "beside the tests\n");
        let mut kept = left_work();
        for round in [1, 2] {
            kept.began_on.push(work::BeganOn {
                at: Seq(6 + round as u64),
                run: RunId(7),
                round,
                head: Some(began.clone()),
            });
        }
        let (agents, round) = given_round_of(dir.path(), kept.clone());
        let (of, _) = of_repo(&repo);
        agents
            .inner
            .projects
            .set(shared([("example".to_string(), Ok(of))].into()));
        kept.records.push_cancels(Seq(9));
        let mut cancelled = round.clone();
        (cancelled.number, cancelled.kept) = (2, Arc::new(kept));

        for (round, expected) in [(round, vec!["beside.txt".to_string()]), (cancelled, Vec::new())] {
            let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
            let reply = RoundReply::new(round.work, round.run, to);
            agents.stop(round, reply);
            let mut asked = Vec::new();
            loop {
                let message = tokio::time::timeout(std::time::Duration::from_secs(10), heard.recv())
                    .await
                    .expect("the round ends")
                    .expect("the channel is open");
                match message {
                    service::Message::HappenedAndKept { event, kept, .. } => {
                        if let engine::Event::RestoreKept { files, .. } = event {
                            asked.extend(files.into_iter().map(|file| file.path));
                        }
                        kept.send(false).expect("the carrier waits for the answer");
                    }
                    service::Message::Happened {
                        event: engine::Event::Returned { .. },
                        ..
                    } => break,
                    _ => {}
                }
            }
            assert_eq!(asked, expected);
        }
    }

    // A restore a person's change settled as the round began took nothing back, so the round is told of no file,
    // though the records it was handed out with still hold the restore as owed. Fails where those records are told all
    // the same.
    #[test]
    fn a_round_is_told_nothing_of_a_restore_a_persons_change_settled_as_it_began() {
        let dir = tempfile::tempdir().unwrap();
        let (_, round) = given_round_of(dir.path(), Work::default());
        let cell = (round.flow.cells.iter())
            .find(|cell| cell.line.is_some())
            .expect("a cell on a line");
        let line = cell.line.as_deref().expect("the cell was chosen for its line");
        let mut work = Work {
            restores: vec![work::restores::Restore {
                at: Seq(3),
                run: RunId(7),
                round: 1,
                began: None,
                agents: Some("abc".to_string()),
                files: vec![work::RestoreFile {
                    path: "built.txt".to_string(),
                    from: None,
                    refused: None,
                }],
            }]
            .into(),
            ..Work::default()
        };
        work.records.push_started(decide::Started {
            run: RunId(7),
            cell: cell.id.clone(),
            at: Seq(1),
            because: Vec::new(),
            basis: Default::default(),
        });
        let told = |settled: &[restoring::CameOf]| taken_back(&round.flow, &work, line, "{path}", settled);
        assert_eq!(told(&[]), ["built.txt"]);
        let settled = restoring::CameOf {
            run: RunId(7),
            round: 1,
            made: None,
        };
        assert_eq!(told(&[settled]), Vec::<String>::new());
    }

    // A round of a line of tests holds its work's turn while it runs, from before the head it begins on is kept, so
    // that no lock step commits beside it. Fails where the round takes no turn, or takes it only as it ends.
    #[tokio::test]
    async fn a_round_of_a_line_of_tests_holds_its_works_turn_as_it_begins() {
        let dir = tempfile::tempdir().unwrap();
        let repo = crate::git::tests::Repo::new("true");
        let (agents, mut round) = given_round_of(dir.path(), Work::default());
        round.cell.tests_only = true;
        let (of, _) = of_repo(&repo);
        let projects = [("example".to_string(), Ok(of))].into();
        agents.inner.projects.set(shared(projects));
        let place = git::place(&agents.inner.data, &git::tag(&agents.inner.installation), round.work);
        git::start(&repo.project, &place, "main", "main", ())
            .await
            .expect("the work starts");
        let of = agents.inner.of(&round.item).expect("the project is read");
        let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let teller = RoundReply::new(round.work, round.run, to).teller();
        let (mut stop, mut testing) = (Stop::never(), None);
        let carried = agents.inner.carry(&round, &teller, &mut stop, &mut testing);
        let looked = async {
            loop {
                let message = heard.recv().await.expect("the head is said before the round ends");
                if let service::Message::HappenedAndKept { event, kept, .. } = message {
                    let begins = matches!(event, engine::Event::BeganOn { .. });
                    let held = of.turns.of(round.work).try_lock_owned().is_err();
                    // The round goes no further than this: no program is started.
                    kept.send(!begins).expect("the round waits for the answer");
                    if begins {
                        return held;
                    }
                }
            }
        };
        let (_, held) = tokio::join!(carried, looked);
        assert!(held, "the round does not hold its work's turn");
    }

    // A take-in of main that conflicts as a run begins is said to the engine, which keeps it, with main's head and the
    // files in conflict. Fails where the round says nothing of it.
    #[tokio::test]
    async fn a_take_in_of_main_that_conflicts_is_said_to_the_engine() {
        use crate::git::tests::{Repo, commit, run};
        let dir = tempfile::tempdir().unwrap();
        let repo = Repo::new("true");
        let (agents, mut round) = given_round_of(dir.path(), Work::default());
        round.cell.takes_main = true;
        round.cell.follows_main = false;
        let (of, _) = of_repo(&repo);
        let projects = [("example".to_string(), Ok(of))].into();
        agents.inner.projects.set(shared(projects));
        let place = git::place(&agents.inner.data, &git::tag(&agents.inner.installation), round.work);
        git::start(&repo.project, &place, "main", "main", ())
            .await
            .expect("the work starts");
        commit(&place.dir, "greeting.txt", "Good night.\n");
        commit(&repo.project.repo, "greeting.txt", "Good day.\n");
        let head = run(&repo.project.repo, &["rev-parse", "main"]);
        let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let teller = RoundReply::new(round.work, round.run, to).teller();
        let (mut stop, mut testing) = (Stop::never(), None);
        let carried = agents.inner.carry(&round, &teller, &mut stop, &mut testing);
        let looked = async {
            loop {
                match heard.recv().await.expect("the conflict is said before the round ends") {
                    service::Message::Happened {
                        event: engine::Event::MainConflicted { main, files, .. },
                        ..
                    } => return (main, files),
                    service::Message::HappenedAndKept { kept, .. } => {
                        kept.send(true).expect("the round waits for the answer");
                    }
                    _ => {}
                }
            }
        };
        let said = tokio::select! {
            biased;
            said = looked => said,
            _ = carried => panic!("the round ended and said no conflict"),
        };
        assert_eq!(said, (head, vec!["greeting.txt".to_string()]));
    }

    // A round this process gave, whose carrying ended and told what came of its try while its reply still waits, is
    // stopped taking that try's spend alone: what came of it is not told again. Well under a second alone; no other
    // test holds a stop that meets a round so.
    #[tokio::test]
    async fn a_round_given_here_and_stopped_as_its_carrying_ends_tells_nothing_of_its_try_again() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), left_work());
        left_by_an_engine(&agents, &round, &[INIT.to_string(), start(1_000), called(1)], 1);
        let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
        let key = (round.work, round.run, round.number);
        let held = agents.inner.held.hold(key, RoundReply::new(round.work, round.run, to));
        // Its carrying has ended: nothing waits for the stop any more.
        drop(held.expect("the round is held"));
        let (other, _) = tokio::sync::mpsc::unbounded_channel();
        agents.stop(round.clone(), RoundReply::new(round.work, round.run, other));
        let mut told = 0;
        let spent = loop {
            let message = tokio::time::timeout(std::time::Duration::from_secs(10), heard.recv())
                .await
                .expect("the round ends")
                .expect("the channel is open");
            match message {
                service::Message::Happened {
                    event: engine::Event::Returned { spent, .. },
                    ..
                } => break spent,
                service::Message::Happened {
                    event: engine::Event::Measured { .. } | engine::Event::Anew { .. },
                    ..
                } => told += 1,
                _ => {}
            }
        };
        assert_eq!(told, 0, "what came of its try was told again");
        assert_eq!(
            (spent.took.usd_micros, spent.took.unpriced, spent.compactions),
            (0, true, 1)
        );
    }

    /// What the loop is told of the round, until it is told one of these.
    async fn heard_until<T>(
        heard: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>,
        mut wanted: impl FnMut(service::Message) -> Option<T>,
    ) -> T {
        loop {
            let message = tokio::time::timeout(std::time::Duration::from_secs(10), heard.recv())
                .await
                .expect("the round ends")
                .expect("the channel is open");
            if let Some(found) = wanted(message) {
                return found;
            }
        }
    }

    // The loop is asked to read the usage of the account a call was made under only where the program says none of it in its
    // stream and has a start of its own to read it: Codex's, not Claude's, whose stream says it with each call, and not
    // for a start run under no account. Fails where Claude's call asks for a read, Codex's does not, or no account is
    // named. Well under a millisecond; no other test holds the choice.
    #[test]
    fn a_call_asks_for_a_read_of_the_usage_only_under_an_account_of_a_program_that_has_a_start_to_read_it() {
        assert_eq!(usage_due(&codex::Codex, Some("plan")).as_deref(), Some("plan"));
        assert_eq!(usage_due(&codex::Codex, None), None);
        assert_eq!(usage_due(&claude::Claude, Some("work")), None);
    }

    /// The line a Codex hook appends after a call, of the thread named.
    fn hooked_call(thread: &str) -> String {
        serde_json::json!({ "hook_event_name": "PostModelRequest", "thread_id": thread, "model": "gpt-6.2-sol",
            "status": "completed", "error": null, "token_usage": { "input_tokens": 100, "cached_input_tokens": 0,
            "cache_write_input_tokens": 0, "output_tokens": 10 } })
        .to_string()
    }

    // A start's stream asks for a read of the account's usage once for the calls that came since it last asked, and for
    // none where none came: as a line of the program is taken after the hook's line for a call, as the program's last
    // line is taken after its last call, and again at the end of the start, where the hook's last lines are drained. A
    // call of a subagent, of another thread, is a call under the same account and is asked for too. Fails where a call
    // asks for no read, one call asks twice, the drain at the end asks where no call came after the last ask, or a
    // subagent's call asks for none. Well under a millisecond; the tests of the try and of the fork hold the asking
    // while they run.
    #[test]
    fn a_stream_asks_for_a_read_once_for_each_call_that_came_and_for_none_again() {
        let program: Arc<dyn Program> = Arc::new(codex::Codex);
        let mut stream = cli::Stream::of(&program);
        let mut asks = UsageAsks::default();
        let mut ask = |stream: &cli::Stream| asks.due(stream, program.as_ref(), Some("plan"));
        stream.line(br#"{"type":"thread.started","thread_id":"main"}"#);
        assert_eq!(ask(&stream), None, "no call yet");
        stream.line(hooked_call("main").as_bytes());
        assert_eq!(ask(&stream).as_deref(), Some("plan"), "a call came");
        assert_eq!(ask(&stream), None, "the same call is not asked for twice");
        stream.line(br#"{"type":"item.completed","item":{"type":"agent_message","text":"done"}}"#);
        assert_eq!(ask(&stream), None, "a line that is no call asks for none");
        stream.line(hooked_call("subagent").as_bytes());
        assert_eq!(
            ask(&stream).as_deref(),
            Some("plan"),
            "a subagent's call is a call under the account"
        );
        stream.line(hooked_call("main").as_bytes());
        stream.line(hooked_call("main").as_bytes());
        assert_eq!(ask(&stream).as_deref(), Some("plan"), "two calls together ask once");
        assert_eq!(
            ask(&stream),
            None,
            "and the drain at the end, which brought no call, asks for none"
        );
    }

    // The account a start runs under is the one asked for, whichever account an earlier ask of the same stream named, and a
    // program whose stream says the usage asks for none whatever calls come. Fails where the account is kept from the
    // first ask, or Claude's calls ask. Well under a millisecond; no other test holds that the helper is given the
    // account of each ask.
    #[test]
    fn a_stream_asks_under_the_account_it_is_given_and_a_program_that_says_its_usage_asks_for_none() {
        let program: Arc<dyn Program> = Arc::new(codex::Codex);
        let mut stream = cli::Stream::of(&program);
        let mut asks = UsageAsks::default();
        stream.line(hooked_call("main").as_bytes());
        assert_eq!(
            asks.due(&stream, program.as_ref(), Some("first")).as_deref(),
            Some("first")
        );
        stream.line(hooked_call("main").as_bytes());
        assert_eq!(
            asks.due(&stream, program.as_ref(), Some("second")).as_deref(),
            Some("second")
        );
        stream.line(hooked_call("main").as_bytes());
        assert_eq!(
            asks.due(&stream, program.as_ref(), None),
            None,
            "under no account none is asked for"
        );
        let claude: Arc<dyn Program> = Arc::new(claude::Claude);
        let mut stream = cli::Stream::of(&claude);
        stream.line(called(1).as_bytes());
        assert_eq!(UsageAsks::default().due(&stream, claude.as_ref(), Some("work")), None);
    }

    // A round stopped after the process of the engine that gave it ended, whose left try printed its result, takes
    // what the result says it cost, not its calls at their prices. Well under a second alone; no other test holds the
    // stop of a left try that printed its result.
    #[tokio::test]
    async fn a_round_stopped_after_its_engine_ended_takes_what_its_left_try_s_result_says() {
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), left_work());
        let stream = [INIT.to_string(), start(1_000), called(1), result("0.03")];
        left_by_an_engine(&agents, &round, &stream, 0);
        let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
        agents.stop(round.clone(), RoundReply::new(round.work, round.run, to));
        let spent = heard_until(&mut heard, |message| match message {
            service::Message::Happened {
                event: engine::Event::Returned { spent, .. },
                ..
            } => Some(spent),
            _ => None,
        })
        .await;
        // What the result says it spent, $0.03, whatever the session cost in all, and all of it known.
        assert_eq!((spent.took.usd_micros, spent.took.unpriced), (30_000, false));
    }

    // The kind of a failed round and when its usage limit resets are told by what the program reported, and no word of
    // the engine's is read for either: a reason that says nothing of the limit gives both from the report alone, and a
    // report that says no limit is no limit. Well under a millisecond; no other test holds the time a report gives.
    #[test]
    fn the_kind_of_a_failed_round_and_when_its_limit_resets_are_told_by_the_report_and_not_by_the_reason() {
        struct At;
        impl Clock for At {
            fn now(&self) -> Result<work::Time, String> {
                Ok(work::Time(1_792_958_400_000))
            }
        }
        let reason = "The command line's result is an error.".to_string();
        let said = program::Fields::default();
        let limit = failed_round(
            reason.clone(),
            "Claude AI usage limit reached|1792962000",
            said,
            None,
            &At,
            &claude::Claude,
        );
        let Carried::Failed(why, kind, said, _) = limit else {
            panic!("a failed round")
        };
        assert_eq!((why.as_str(), kind), (reason.as_str(), Failure::UsageLimit));
        assert_eq!(said.resets, Some(1_792_962_000_000));
        let other = failed_round(
            reason,
            "API Error: 529 Overloaded resets 5pm",
            program::Fields::default(),
            None,
            &At,
            &claude::Claude,
        );
        let Carried::Failed(_, kind, ..) = other else {
            panic!("a failed round")
        };
        assert_ne!(kind, Failure::UsageLimit);
    }

    // A left try whose result says the account's usage limit refused it fails of that kind, which holds every work's
    // rounds as one wait (decision a-shared-cause-is-one-wait), and not as a crash in passing. Well under a second
    // alone; no other test holds a limit a left try met.
    #[tokio::test]
    async fn a_left_try_that_met_the_usage_limit_fails_of_that_kind() {
        let refused = serde_json::json!({ "type": "assistant", "parent_tool_use_id": null, "error": "rate_limit",
            "api_error": "usage_limit_reached", "api_error_status": 429,
            "message": { "content": [{ "type": "text", "text": "You've hit your weekly limit · resets 11pm" }] } });
        let limit = serde_json::json!({ "type": "result", "subtype": "success", "is_error": true,
            "api_error_status": 429, "api_error": "usage_limit_reached", "terminal_reason": "api_error",
            "total_cost_usd": 0.0, "result": "You've hit your weekly limit · resets 11pm" });
        let dir = tempfile::tempdir().unwrap();
        let (agents, round) = given_round_of(dir.path(), left_work());
        left_by_an_engine(
            &agents,
            &round,
            &[INIT.to_string(), refused.to_string(), limit.to_string()],
            0,
        );
        let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
        agents.give(round.clone(), RoundReply::new(round.work, round.run, to));
        let failed = heard_until(&mut heard, |message| match message {
            service::Message::Happened {
                event: engine::Event::Failed { failure, why, .. },
                ..
            } => Some((failure, why)),
            _ => None,
        })
        .await;
        assert_eq!(failed.0, Failure::UsageLimit, "{}", failed.1);
    }
}
