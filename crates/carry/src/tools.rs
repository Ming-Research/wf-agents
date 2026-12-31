//! The tools an agent may ask for: `query`, one read-only SQL query on the store, run in a thread of its own and
//! interrupted where it is withdrawn (the module `query`); `version`, a version of a datum the asking cell is given,
//! answered at once from the work as it is kept (the module `version`); and `run_tests`, which runs the tests and checks
//! the request names, as the host runs them ([`Host::run_tests`]): the project's check command where the local
//! repository is the host, the fast workflow of the project's CI where GitHub is, each on the commit the request names
//! or else the last commit of the work's branch, which the local host checks out; a request that names neither a test
//! nor a check runs nothing on GitHub. A tool's result is all an agent learns of it, so what goes wrong in running it is
//! said in its result, once: it is not tried again here, and the agent may ask again. What only keeps the host from
//! running it for now, GitHub's limit or fault, a run no machine takes or a fault of the network ([`Failed::held`]), is
//! no result: the call is said to be held, the engine waits, and the same call is given again. Withdrawn, what runs it
//! is stopped. A `run_tests` that names no commit, of a branch that does not merge into main's head, is answered at once
//! with the files in conflict (the module `conflict`). The result is held whole by the work, which keeps it in the
//! records unless the tool's file says its results are not kept, as those of `query` and `version` (crate `work`, module
//! `made_again`), and a result too long for a message is kept whole in a file of the temporary directory for the round
//! it is given to ([`keep_wholes`], removed by [`sweep`]); what a message gives of it is cut as the tool's words say
//! ([`given`]), and of `version`, as [`given_versions`] says.

mod conflict;
pub(crate) mod lock;
mod query;
mod version;

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use decide::HaltId;
use flow::agents::{LockWords, ResultGiven, Tool, fill};
use serde::Deserialize;
use service::{CallReply, MeasureCancel, RecoveryCall, RecoveryRead, ToolCall, Tools as ToolsTrait};
use store::WorkNumber;
use tokio::sync::Mutex;

use crate::dropping::{Dropped, Dropping};
use crate::git;
use crate::held::{Held, Stop};
use crate::host::{Asking, Branch, Failed, Host, Measure, Named, test_names_on_one_line};
use crate::settings::Project;
use service::Swap;

pub use lock::{Locking, Turns};
#[cfg(test)]
pub(crate) use query::tables;
pub use query::{Cancel, Limits, QUERY, Querying};
pub use version::{Words as VersionWords, given as given_versions};
pub use work::VERSION;

/// The name of the tool that runs the work's tests and checks.
pub const RUN_TESTS: &str = "run_tests";

/// The tools, run on this host, with the works' worktrees in the data directory.
pub struct Tools<H> {
    inner: Arc<Inner<H>>,
}

struct Inner<H> {
    host: H,
    project: Project,
    data: PathBuf,
    /// The installation's part of the names of the works' worktrees.
    tag: String,
    /// The lock of the project's repository, which the acts hold while they work in it: a call of `run_tests` holds it
    /// while a local host makes and takes away the checkout the command runs on.
    repository: Arc<Mutex<()>>,
    /// What the tools say in the words beside the flows.
    said: Said,
    /// The calls given, by the work, the call and how many times the call was held in the records it was given with: a
    /// call given again after its wait is another to carry out.
    held: Held<(WorkNumber, HaltId, usize), CallReply>,
    /// The cancels of the measurements of each call carried out, by the work and the call.
    dropping: std::sync::Mutex<BTreeMap<(WorkNumber, HaltId), Arc<Dropping>>>,
    /// The tool `query`, closed until the settings open it.
    query: Querying,
    /// What a request for the lock files runs: the project's lock commands, and with what; a refresh of the project's
    /// declaration replaces the commands, and the lock of the repository and the turns stay.
    locking: Arc<Swap<Locking>>,
}

/// What came of a call.
enum Answer {
    Result(String),
    Withdrawn,
    /// The host could not carry it out for now: it is held, and asked again after a wait.
    Held(decide::Hindrance),
}

/// What the tools say in the words beside the flows, beside what each tool's own file says.
#[derive(Clone, Debug, Default)]
pub struct Said {
    /// What an agent is told of a request of `run_tests` that cannot be read, from `agents/tools/run_tests.toml`:
    /// `{error}` what the reading said.
    pub unreadable: Option<String>,
    /// What it is told where the check could not be run: `{why}` what stopped it.
    pub could_not: String,
    /// The result of a halt withdrawn, from `agents/halts.toml`.
    pub withdrawn: String,
    /// What it is told of a tool the engine does not have, from `agents/halts.toml`: `{name}` the name, `{tools}` the
    /// tools there are.
    pub no_such_tool: String,
    /// What it says of a request for the lock files, from `agents/tools/run_tests.toml`.
    pub lock: LockWords,
    /// The tool `version`, as `agents/tools/version.toml` defines it; none where the files define no such tool.
    pub version: Option<VersionWords>,
}

impl Said {
    /// What the tools say in the words these files beside the flows hold: of the tool `run_tests` what its own file
    /// says, and of the halts the engine ends itself what `agents/halts.toml` says; or why the tool's file lacks what
    /// the engine says where its check could not be run.
    pub fn of(beside: &flow::agents::Agents) -> Result<Self, String> {
        let tool = beside.tools.get(RUN_TESTS);
        let could_not = (tool.and_then(|tool| tool.could_not_check.clone())).filter(|text| !text.trim().is_empty());
        let could_not = could_not.ok_or_else(|| {
            let file = beside.root.join("agents/tools").join(format!("{RUN_TESTS}.toml"));
            format!("{}: could_not_check must not be missing or empty", file.display())
        })?;
        let lock = tool.and_then(|tool| tool.lock.clone()).ok_or_else(|| {
            let file = beside.root.join("agents/tools").join(format!("{RUN_TESTS}.toml"));
            format!("{}: [lock] must not be missing", file.display())
        })?;
        if tool.is_none_or(|tool| tool.run.is_none()) {
            let file = beside.root.join("agents/tools").join(format!("{RUN_TESTS}.toml"));
            return Err(format!("{}: [run] must not be missing", file.display()));
        }
        Ok(Said {
            lock,
            version: VersionWords::of(beside)?,
            unreadable: tool.and_then(|tool| tool.unreadable.clone()),
            could_not,
            withdrawn: beside.halts.withdrawn.clone(),
            no_such_tool: beside.halts.no_such_tool.clone(),
        })
    }
}

impl<H: Host> Tools<H> {
    /// The tools on this host in this project, with this data directory, which is an absolute path, the
    /// installation's tag, the tool `query` and what they say in the words beside the flows.
    pub fn new(
        host: H,
        project: Project,
        data: PathBuf,
        tag: String,
        repository: Arc<Mutex<()>>,
        query: Querying,
        said: Said,
    ) -> Self {
        Tools {
            inner: Arc::new(Inner {
                host,
                project,
                data,
                tag,
                repository,
                said,
                held: Held::new(),
                dropping: Default::default(),
                query,
                locking: Swap::new(Locking::none()),
            }),
        }
    }

    /// The same tools, a request for the lock files running what the cell gives, which a refresh of the project's
    /// declaration replaces.
    pub fn declared_by(self, locking: Arc<Swap<Locking>>) -> Self {
        let mut inner = Arc::into_inner(self.inner).expect("the tools are not shared yet");
        inner.locking = locking;
        Tools { inner: Arc::new(inner) }
    }
}

impl<H: Host> ToolsTrait for Tools<H> {
    fn measurement_recovery(&self, call: &RecoveryCall<'_>) -> Vec<store::Recovery> {
        // default: an input that is no request names no measurement, and the call itself is answered with why it is
        // none (`answer`), so the fault is said there.
        let Ok(named) = asked(call.input) else {
            return Vec::new();
        };
        self.inner.host.measurement_recovery(call, &named)
    }

    fn read_measurement_recovery<'a>(
        &'a self,
        recoveries: &'a [store::Recovery],
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<RecoveryRead, String>> + Send + 'a>> {
        Box::pin(async {
            self.inner
                .host
                .read_measurement_recovery(recoveries)
                .await
                .map_err(|failed| failed.why)
        })
    }

    fn follow_measurement_recovery(
        &self,
        run: u64,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), String>> + Send + '_>> {
        Box::pin(async move {
            self.inner
                .host
                .follow_measurement_recovery(run)
                .await
                .map_err(|failed| failed.why)
        })
    }

    fn call(&self, call: ToolCall, reply: CallReply) {
        self.prune(&call);
        let key = (call.work, call.call, call.kept.records.holds(call.call));
        let saying = reply.saying();
        let hosting = reply.hosting();
        let Some(stop) = self.inner.held.hold(key, reply) else {
            return;
        };
        // The cancels already recorded hold for a call carried out again after the engine started again.
        let dropping = self.inner.dropping((call.work, call.call));
        for one in (call.kept.measures_cancelled.after(0).iter()).filter(|one| one.call == call.call) {
            if let Some(acted) = call.kept.acted_for(one.at) {
                // default: whoever cancels a measurement gives a reason, so only a record that kept none says none.
                let why = acted.why.clone().unwrap_or_default();
                dropping.drop_measure(
                    one.place,
                    Dropped {
                        by: acted.by.clone(),
                        why,
                    },
                );
            }
        }
        let mut stop = (stop.saying(saying).hosting(hosting))
            .dropping(dropping)
            .workflow_call(call.call, call.kept.clone())
            .measurements(
                call.measurement.clone(),
                decide::held_back_since(&call.flow.flow, &call.kept.records).is_some(),
            )
            .test_time(call.test_time)
            .fast_medians(call.fast_medians.clone())
            .fast_usual(call.fast_usual.clone(), call.queue_lines.clone())
            .red_on_main(call.red_on_main.clone())
            .red_checks_on_main(call.red_checks_on_main.clone())
            .built_on_machine(call.built_on.clone())
            .machine_faults(call.machine_faults.clone())
            .turns_without_end(call.turns_without_end.clone())
            .ended_turns(call.ended_turns.clone())
            .began(began(&call));
        let inner = self.inner.clone();
        tokio::spawn(async move {
            // What came of the answer to a `query`, which the records keep beside it.
            let mut outcome = None;
            let answered = if call.name == QUERY {
                // The query runs in a thread of its own, within its time limit; withdrawn, it is interrupted.
                let asked = inner.clone();
                let input = call.input.clone();
                let cancel = Arc::new(query::Cancel::default());
                let told = cancel.clone();
                let mut running = tokio::task::spawn_blocking(move || asked.query.answer(&input, &told));
                tokio::select! {
                    said = &mut running => {
                        // default: a query thread that fails to join is answered with the tool's own "unavailable" words,
                        // which the agent reads and the records keep as failed.
                        let said = said.unwrap_or_else(|_| inner.query.unavailable());
                        outcome = Some(said.outcome);
                        Answer::Result(said.text)
                    }
                    () = stop.told() => {
                        cancel.tell();
                        Answer::Withdrawn
                    }
                }
            } else if let (VERSION, Some(words)) = (call.name.as_str(), &inner.said.version) {
                Answer::Result(words.answer(&call.flow, &call.kept, call.run, &call.input))
            } else {
                let place = git::place(&inner.data, &inner.tag, call.work);
                // Where what the work says of itself cannot be read, the call is answered with why.
                let answered = async {
                    // What the work says of itself and the name of its merge, as the acts work them out, so that the pull
                    // request the tool brings up to date says what the check before the merge has it say.
                    let about = crate::acts::about(&call.flow, &call.kept)?;
                    let name = crate::acts::name(&call.flow, &call.kept, call.work, &inner.project.commits)?;
                    let branch = Branch {
                        work: call.work,
                        item: call.item.number,
                        title: &name,
                        about: &about,
                        place: &place,
                        continues: None,
                        batch: call.flow.root == Some(flow::Root::Batch),
                    };
                    let tools = flow::form::tools(&call.flow);
                    let told = Told {
                        said: &inner.said,
                        tools: &tools,
                    };
                    // The commands the declaration gives as the call begins, one reading for the whole call.
                    let locking = inner.locking.get();
                    let asked = Call {
                        id: call.call,
                        name: &call.name,
                        input: &call.input,
                        locking: &locking,
                        may_change: may_change(&call),
                        batches: driver::mq::batches(&call.flow, &call.kept),
                        kept: &call.kept,
                    };
                    Ok::<_, String>(
                        answer(
                            &inner.host,
                            &inner.project,
                            &branch,
                            &told,
                            &asked,
                            &inner.repository,
                            &mut stop,
                        )
                        .await,
                    )
                };
                // default: where what the work says of itself cannot be read, the call is answered with why.
                answered.await.unwrap_or_else(Answer::Result)
            };
            let result = match answered {
                Answer::Result(result) => result,
                Answer::Withdrawn => inner.said.withdrawn.clone(),
                // Held, the call has no result: the engine waits and asks again.
                Answer::Held(held) => {
                    if let Some(reply) = inner.held.take(key) {
                        reply.held(held.obstacle, held.retry);
                    }
                    return;
                }
            };
            if let Some(reply) = inner.held.take(key) {
                match outcome {
                    Some(outcome) => reply.queried(result, outcome),
                    None => reply.done(result),
                }
            }
        });
    }

    fn cancel_measure(&self, cancel: &MeasureCancel<'_>) -> bool {
        // A call not carried out now reads the cancel from the records as it is given again.
        let one = Dropped {
            by: cancel.by.clone(),
            why: cancel.why.to_string(),
        };
        (self.inner.dropping_of((cancel.work, cancel.call)))
            .is_none_or(|dropping| dropping.drop_measure(cancel.place, one))
    }

    fn withdraw(&self, call: ToolCall, reply: CallReply) {
        self.prune(&call);
        let key = (call.work, call.call, call.kept.records.holds(call.call));
        if let Some(reply) = self.inner.held.stop(key, reply) {
            reply.done(self.inner.said.withdrawn.clone());
        }
    }
}

impl<H> Inner<H> {
    fn dropped_calls(&self) -> std::sync::MutexGuard<'_, BTreeMap<(WorkNumber, HaltId), Arc<Dropping>>> {
        // default: a poisoned lock is taken as it is, as each change is one insert or removal.
        self.dropping.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The cancels of the call's measurements, made where there are none yet.
    fn dropping(&self, call: (WorkNumber, HaltId)) -> Arc<Dropping> {
        self.dropped_calls().entry(call).or_default().clone()
    }

    /// The cancels of the call's measurements, where the call is carried out.
    fn dropping_of(&self, call: (WorkNumber, HaltId)) -> Option<Arc<Dropping>> {
        self.dropped_calls().get(&call).cloned()
    }
}

impl<H> Tools<H> {
    /// Forgets the calls of the work whose result the loop has taken, as its records show them.
    fn prune(&self, call: &ToolCall) {
        let records = &call.kept.records;
        (self.inner.held).prune(|(work, id, _)| *work == call.work && records.done.iter().any(|d| d.halt == *id));
        (self.inner.dropped_calls())
            .retain(|(work, id), _| *work != call.work || !records.done.iter().any(|d| d.halt == *id));
    }
}

/// Each result of the work a message gives otherwise than the work holds it, the work holding each whole: a
/// result of the tool `query` longer than its file says a message gives, cut as the tool cuts it; one of a tool whose
/// file says what a test said ([`flow::agents::ResultWords::given`]), with what each test said cut as those words say;
/// one of a tool whose file gives a bound, cut at it, with the words that follow a cut one; and any, its end of
/// whitespace left off. A cut one says which file of `dir` holds its whole ([`keep_wholes`]). Each is given with the
/// sentence a round is given in its place where the round's results together pass the bytes the words allow
/// ([`left_out_of`]). A result of `version` is not among them: [`given_versions`] gives it. Of the calls named, which
/// are those a round may be given (`context::needs`), so that no result is worked out that no round is sent.
pub fn given(
    work: &work::Work,
    tools: &BTreeMap<String, Tool>,
    words: &flow::agents::Results,
    dir: &Path,
    calls: impl IntoIterator<Item = HaltId>,
) -> BTreeMap<HaltId, context::GivenResult> {
    (calls.into_iter())
        .filter_map(|call| {
            let (call, asked) = work.halts.get_key_value(&call)?;
            let work::Halt::Asked(work::Ask::Tool { name, input }) = asked else {
                return None;
            };
            if name == VERSION {
                return None;
            }
            // default: a result that cannot be read is left out here, and the round is refused as it is given it.
            let result = work.result_text(*call).ok().flatten()?;
            let result: &str = &result;
            let tool = tools.get(name);
            let file = file_of(dir, *call).display().to_string();
            let given = match tool.and_then(|t| t.given_bytes) {
                Some(bytes) if name == QUERY => Querying::cut(result.trim_end(), input, bytes, &file),
                _ => {
                    let shown = shortened(result, tool);
                    let each_cut = shown != result;
                    cut(
                        &shown,
                        result.len(),
                        each_cut,
                        tool.and_then(|t| t.given.as_ref()),
                        &file,
                    )
                }
            };
            let left_out = left_out_of(words, filed(work, *call, tool), result.len(), &file);
            Some((*call, context::GivenResult { full: given, left_out }))
        })
        .collect()
}

/// Whether the whole result of the call is written to its file for the round it is given to, whether a message gives
/// it whole, cut or not at all: a result of a tool that keeps its results, or of a call that brought in what the
/// records hold nowhere else, as a view that read the project's host. A result of a tool that keeps none, as `query`,
/// `version` and `look`, is worked out again when asked again, and has a file only where it is cut (decision
/// a-tools-result-is-kept-whole-and-given-cut).
fn filed(work: &work::Work, call: HaltId, tool: Option<&Tool>) -> bool {
    filed_result(work.brought.contains_key(&call), tool)
}

fn filed_result(brought: bool, tool: Option<&Tool>) -> bool {
    // default: a call of a tool the words beside the flows do not name is filed as a kept tool's result is, so that
    // its whole is never lost.
    brought || tool.is_none_or(|tool| tool.kept)
}

/// The sentence a round is given in place of a result it is not given whole, as `results.toml` words it: of a result
/// written to its file ([`filed`]), how many bytes, `size`, the whole is and the `file` that holds it; of one worked out
/// again when asked again, that it may be asked for again.
fn left_out_of(words: &flow::agents::Results, filed: bool, size: usize, file: &str) -> String {
    match filed {
        true => fill(&words.left_out, &[("size", &size.to_string()), ("file", file)]),
        false => fill(&words.not_given, &[("most", &words.bytes.to_string())]),
    }
}

/// How many days a file of a cut result is kept after it was last written ([`sweep`]).
pub const KEPT_DAYS: u64 = 7;

/// The directory in a work's temporary directory that holds the whole results written for its agent to read.
const RESULTS: &str = "results";

/// Where the works' temporary directories are, under the machine's temporary directory. The installation's tag keeps
/// two installations of a machine apart. The name is short, since a unix socket's path under it is limited.
pub fn works_dir(temp: &Path, tag: &str) -> PathBuf {
    temp.join(format!("wf-{tag}"))
}

/// The temporary directory of one work, which its agents' programs are given as `TMPDIR` and may edit: no other
/// work's agents are given it, and it is removed as the work ends. Never in a worktree, so that nothing of it can be
/// committed.
pub fn work_dir(temp: &Path, tag: &str, work: WorkNumber) -> PathBuf {
    works_dir(temp, tag).join(work.0.to_string())
}

/// Where the whole results of a work are kept for its agent to read, in the work's temporary directory.
pub fn files_dir(temp: &Path, tag: &str, work: WorkNumber) -> PathBuf {
    work_dir(temp, tag, work).join(RESULTS)
}

/// Removes a work's temporary directory and all it holds, not following a link; one that is not there is passed.
pub async fn remove_work_dir(dir: &Path) -> Result<(), String> {
    match tokio::fs::remove_dir_all(dir).await {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{}: {e}", dir.display())),
    }
}

/// The file the whole result of a call is kept in.
fn file_of(dir: &Path, call: HaltId) -> PathBuf {
    dir.join(format!("{}.txt", call.0))
}

/// Whether a message gives this result of the tool cut: at its bound, or, of a tool whose file says what a test said,
/// with what some test said cut, so that the whole is in a file either way.
fn is_cut(name: &str, result: &str, tool: Option<&Tool>) -> bool {
    let Some(tool) = tool else { return false };
    match (name == QUERY, tool.given_bytes, &tool.given) {
        (true, Some(bytes), _) => result.trim_end().len() > bytes,
        (_, _, Some(given)) => {
            let shown = shortened(result, Some(tool));
            shown != result || shown.len() > given.bound
        }
        _ => false,
    }
}

/// A result of a tool whose file says what a test said, with what each test said cut as those words say, which a
/// message gives in place of the whole the records hold; any other as it is.
fn shortened<'a>(result: &'a str, tool: Option<&Tool>) -> Cow<'a, str> {
    match tool {
        Some(tool) => tool.shortened(result),
        None => Cow::Borrowed(result),
    }
}

/// Of the calls named, the results written to their files ([`filed`]) and those a message gives cut, each with the file
/// of `dir` that [`given`] says holds its whole. A result whose text the work no longer holds has none.
pub fn wholes<'a>(
    work: &'a work::Work,
    tools: &BTreeMap<String, Tool>,
    dir: &Path,
    calls: impl IntoIterator<Item = HaltId>,
) -> Vec<(PathBuf, Cow<'a, str>)> {
    (calls.into_iter())
        .filter_map(|call| {
            let (call, asked) = work.halts.get_key_value(&call)?;
            let work::Halt::Asked(work::Ask::Tool { name, .. }) = asked else {
                return None;
            };
            let result = (name != VERSION)
                // default: a result that cannot be read gets no file, and the round is refused as it is given it.
                .then(|| work.result_text(*call).ok().flatten())
                .flatten()?;
            let tool = tools.get(name);
            (filed(work, *call, tool) || is_cut(name, &result, tool))
                .then(|| (file_of(dir, *call), Cow::Owned(result.to_string())))
        })
        .collect()
}

/// Writes each whole result [`wholes`] names of the calls a round is given, as the round is made ready: a result's file
/// is for the round it is given to, and is written for no other (decision
/// a-cut-results-file-is-for-the-round-it-is-given-to). The sweep removes it once it is old ([`sweep`]).
pub async fn keep_wholes(
    work: &work::Work,
    tools: &BTreeMap<String, Tool>,
    dir: &Path,
    calls: impl IntoIterator<Item = HaltId>,
) -> Result<(), String> {
    write_wholes(dir, wholes(work, tools, dir, calls)).await
}

/// Restores whole results from a fork's request snapshot.
pub async fn keep_fork_results(
    results: &[service::ForkResultFile],
    tools: &BTreeMap<String, Tool>,
    dir: &Path,
) -> Result<(), String> {
    let wholes = results
        .iter()
        .filter_map(|result| {
            let tool = tools.get(&result.tool);
            (result.tool != VERSION && (filed_result(result.brought, tool) || is_cut(&result.tool, &result.text, tool)))
                .then(|| (file_of(dir, result.call), Cow::Borrowed(result.text.as_ref())))
        })
        .collect();
    write_wholes(dir, wholes).await
}

async fn write_wholes(dir: &Path, wholes: Vec<(PathBuf, Cow<'_, str>)>) -> Result<(), String> {
    if wholes.is_empty() {
        return Ok(());
    }
    tokio::fs::create_dir_all(dir)
        .await
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    for (file, result) in wholes {
        tokio::fs::write(&file, result.as_bytes())
            .await
            .map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(())
}

/// Removes, from the results of each work under `root` ([`works_dir`]), each file written more than [`KEPT_DAYS`]
/// days before `now`. No directory is removed, since a work's is its agents' `TMPDIR` until the work ends, and what
/// its agents wrote there is left to them. What cannot be removed is left.
pub async fn sweep(root: &Path, now: std::time::SystemTime) {
    let old = std::time::Duration::from_secs(KEPT_DAYS * 24 * 3600);
    // default: it is a best-effort removal of old copies of results, and what cannot be listed, read or removed is left
    // to the next sweep, as its doc says.
    let Ok(mut works) = tokio::fs::read_dir(root).await else {
        return;
    };
    // default: it is a best-effort removal of old copies of results, and what cannot be listed, read or removed is left
    // to the next sweep, as its doc says.
    while let Ok(Some(work)) = works.next_entry().await {
        // default: it is a best-effort removal of old copies of results, and what cannot be listed, read or removed is
        // left to the next sweep, as its doc says.
        let Ok(mut files) = tokio::fs::read_dir(work.path().join(RESULTS)).await else {
            continue;
        };
        // default: it is a best-effort removal of old copies of results, and what cannot be listed, read or removed is
        // left to the next sweep, as its doc says.
        while let Ok(Some(file)) = files.next_entry().await {
            let written = file.metadata().await.and_then(|m| m.modified());
            if written.is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > old)) {
                // default: it is a best-effort removal of old copies of results, and what cannot be listed, read or
                // removed is left to the next sweep, as its doc says.
                let _ = tokio::fs::remove_file(file.path()).await;
            }
        }
    }
}

/// A result as it is given, `shown` being what a message gives of the `size` bytes the record holds: its end of
/// whitespace left off, and cut at the most bytes the tool's words allow, at a whole character, with the words that
/// follow a cut one saying how much was given, how many bytes the record holds, and the `file` that holds it whole; as
/// it is where they allow it all, except that where `each_cut` says some test's words were cut in `shown`, the words
/// for that, saying the same of the file, follow it.
fn cut(shown: &str, size: usize, each_cut: bool, given: Option<&ResultGiven>, file: &str) -> String {
    let Some(given) = given else {
        return shown.trim_end().to_string();
    };
    let text = given.cut_with(shown, |kept, _| {
        fill(
            &given.cut,
            &[("given", kept), ("size", &size.to_string()), ("file", file)],
        )
    });
    // What some test said is cut and the result is not cut at its bound, so no words after it say the file that holds
    // the whole: these do.
    match each_cut && shown.len() <= given.bound {
        true => {
            let words = fill(&given.cut_each, &[("size", &size.to_string()), ("file", file)]);
            format!("{text}\n\n{words}")
        }
        false => text,
    }
}

/// What a result of `answer` says that is the flow's: the words the tools say, and the tools the flow gives its agents.
struct Told<'a> {
    said: &'a Said,
    tools: &'a [&'a str],
}

/// A call of a tool, other than `query`, as it is run: which call of the work it is, the tool, what it is run on, what a
/// request for the lock files runs, and whether the cell that asks may change the work's branch.
struct Call<'a> {
    id: HaltId,
    name: &'a str,
    input: &'a str,
    locking: &'a Locking,
    may_change: bool,
    batches: bool,
    kept: &'a work::Work,
}

/// When the call began, as the work's records say it: the time of the entry that recorded it. None where the records do
/// not hold the call, or have no time for its entry.
fn began(call: &ToolCall) -> Option<work::Time> {
    let called = call
        .kept
        .records
        .halted
        .iter()
        .find(|called| called.halt == call.call)?;
    call.kept.time_of(called.at)
}

/// Whether the cell whose run makes the call may change the work's branch: the cell of its run is found in the work's
/// records and in the flow. A cell whose agents only read, or change only the project's tests, may not; nor may a call
/// whose run or cell is not found, which is never taken for one that may.
fn may_change(call: &ToolCall) -> bool {
    let started = call.kept.records.started.iter().find(|started| started.run == call.run);
    let cell = started.and_then(|started| call.flow.cells.iter().find(|cell| cell.id == started.cell));
    cell.is_some_and(|cell| !cell.reads_only && !cell.tests_only)
}

/// Runs the tool the call names on the work's branch, with the call's input, and gives its result.
async fn answer(
    host: &impl Host,
    project: &Project,
    branch: &Branch<'_>,
    told: &Told<'_>,
    call: &Call<'_>,
    repository: &Mutex<()>,
    stop: &mut Stop,
) -> Answer {
    let name = call.name;
    if name != RUN_TESTS {
        let tools = told.tools.join(", ");
        let places = [("name", name), ("tools", tools.as_str())];
        return Answer::Result(fill(&told.said.no_such_tool, &places));
    }
    let asking = Asking::Call(call.id);
    let checked = match asked(call.input) {
        Err(why) => Ok(Some(
            told.said
                .unreadable
                .as_deref()
                // default: where the words for an unreadable request are none the error itself is the answer, so it is
                // still said.
                .map_or(why.clone(), |words| fill(words, &[("error", &why)])),
        )),
        Ok(mut named) => {
            match host.refuse_tests(&named) {
                Ok(Some(refused)) => return Answer::Result(refused),
                Err(why) => return Answer::Result(fill(&told.said.could_not, &[("why", &why)])),
                Ok(None) => {}
            }
            // The lock files come first, so that what else is named runs on the commit that holds them.
            if named.lock && stop.direct_reading(asking).is_none() {
                let update = lock::Update {
                    project,
                    repository,
                    branch,
                    words: &told.said.lock,
                    may_change: call.may_change,
                    asking,
                    kept: call.kept,
                };
                match lock::update(call.locking, &update, &named, stop).await {
                    Err(failed) => return Answer::Result(fill(&told.said.could_not, &[("why", &failed.why)])),
                    Ok(lock::Updated::Said(said)) => return Answer::Result(said),
                    Ok(lock::Updated::Withdrawn) => return Answer::Withdrawn,
                    Ok(lock::Updated::Standing { commit, said }) => {
                        named.lock_commit = Some(commit);
                        if named.asks_only_lock() {
                            return Answer::Result(said);
                        }
                        named.lock_said = Some(said);
                    }
                }
            }
            match run_tests(host, project, branch, &named, (asking, call.batches), repository, stop).await {
                Err(Failed {
                    hindrance: Some(hindrance),
                    ..
                }) => return Answer::Held(hindrance),
                Err(failed) => Err(fill(&told.said.could_not, &[("why", &failed.why)])),
                Ok(found) => Ok(found.map(|result| named.with_lock(result))),
            }
        }
    };
    match checked {
        Ok(Some(said)) | Err(said) => Answer::Result(said),
        Ok(None) => Answer::Withdrawn,
    }
}

/// A recorded direct result belongs to the original commit. Only a new run needs a conflict check.
/// Runs the tests and checks as the host does, unless the request names no commit and the work's branch does not merge
/// into main's head as the host last gave it, which is said at once. A named commit is run whatever it merges into: it
/// has no pull request and never merges as it is. An `Err` says why it could not run, and where the host only could not
/// for now, that it holds the call ([`Failed::held`]).
pub(crate) async fn run_tests(
    host: &impl Host,
    project: &Project,
    branch: &Branch<'_>,
    named: &Named,
    (asking, batches): (Asking, bool),
    repository: &Mutex<()>,
    stop: &mut Stop,
) -> Result<Option<String>, Failed> {
    // `commit`, not `revision()`: the commit a request for the lock files selects is the branch's head.
    if !batches
        && named.commit.is_none()
        && stop.direct_reading(asking).is_none()
        && let Some(said) = conflict::found(project, branch.place, &host.kept_main()).await?
    {
        return Ok(Some(said));
    }
    host.run_tests(branch, named, asking, repository, stop).await
}

/// A request of `run_tests`: the tests, the checks, the measurements and the workflow files it names, each list left
/// out where it names none, the commit to run them on, left out for the last commit of the work's branch, and `lock`,
/// left out for the lock files as they are.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    #[serde(default)]
    tests: Vec<String>,
    #[serde(default)]
    checks: Vec<String>,
    #[serde(default)]
    measure: Vec<MeasureAsked>,
    #[serde(default)]
    workflows: Vec<String>,
    #[serde(default)]
    log: Vec<String>,
    #[serde(default)]
    commit: Option<String>,
    #[serde(default)]
    lock: bool,
}

/// A measurement a request names: its name, the inputs of its workflow it sets, left out where it sets none, and the
/// resolution of each metric it sets in place of the declaration's, left out where it sets none.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MeasureAsked {
    name: String,
    #[serde(default)]
    inputs: BTreeMap<String, String>,
    #[serde(default)]
    resolution: BTreeMap<String, flow::agents::Resolution>,
}

/// What a request names, each test and check trimmed and taken once, a blank one left out, and each measurement in the
/// order named, its name and its inputs' names trimmed; an input with nothing in it names nothing. Or why the input is
/// not a request, as the reading says it.
fn asked(input: &str) -> Result<Named, String> {
    if input.trim().is_empty() {
        return Ok(Named::default());
    }
    let request: Request = serde_json::from_str(input).map_err(|e| e.to_string())?;
    test_names_on_one_line(&request.tests)?;
    let once = |names: Vec<String>| {
        let mut taken: Vec<String> = Vec::new();
        for name in names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
            if !taken.iter().any(|t| t == name) {
                taken.push(name.to_string());
            }
        }
        taken
    };
    // A measurement and an input are named, and an input's value is data to the workflow that measures (principle
    // agent-writing-is-data): none holds a character a shell would treat specially.
    let mut measure = Vec::new();
    for asked in request.measure {
        let name = asked.name.trim().to_string();
        if !flow::agents::is_a_name(&name) {
            return Err(format!(
                "the measurement {name:?} is no name: a name holds letters, digits, `_` and `-`"
            ));
        }
        let mut inputs = BTreeMap::new();
        for (input, value) in asked.inputs {
            let input = input.trim().to_string();
            if !flow::agents::is_a_name(&input) {
                return Err(format!(
                    "the input {input:?} of the measurement {name} is no name: a name holds letters, digits, `_` \
                     and `-`"
                ));
            }
            if !value.chars().all(value_character) {
                return Err(format!(
                    "the value {value:?} of the input {input} of the measurement {name} holds a character that is none \
                     of a letter, a digit, a space and `_-.,/:=+`"
                ));
            }
            inputs.insert(input, value);
        }
        let resolution = (asked.resolution.into_iter())
            .map(|(metric, part)| (metric.trim().to_string(), part))
            .collect();
        measure.push(Measure {
            name,
            inputs,
            resolution,
        });
    }
    // A workflow is named by the file of the commit that holds it, under `.github/workflows/`, and nothing else: the
    // name is matched with the `path` of GitHub's runs, never made into a path or a command.
    let workflows = once(request.workflows);
    for name in &workflows {
        if !is_a_workflow_file(name) {
            return Err(format!(
                "the workflow {name:?} is no file name: a name holds letters, digits, `_`, `-` and `.`, and ends in \
                 `.yml` or `.yaml`"
            ));
        }
    }
    Ok(Named {
        tests: once(request.tests),
        checks: once(request.checks),
        measure,
        workflows,
        log: once(request.log),
        commit: (request.commit.map(|c| c.trim().to_string())).filter(|c| !c.is_empty()),
        lock_commit: None,
        lock_said: None,
        lock: request.lock,
    })
}

/// Whether a name is the file name of a workflow: letters, digits, `_`, `-` and `.`, not beginning with a `.`,
/// ending in `.yml` or `.yaml`, so that it holds no `/` and no `..`.
fn is_a_workflow_file(name: &str) -> bool {
    let stem = name.strip_suffix(".yml").or_else(|| name.strip_suffix(".yaml"));
    stem.is_some_and(|stem| {
        !stem.is_empty()
            && !stem.starts_with('.')
            && !stem.contains("..")
            && stem
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    })
}

/// Whether a character may be in the value an agent gives an input of a measurement's workflow.
fn value_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.' | ',' | '/' | ':' | '=' | '+')
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::git::tests::{Repo, TAG};
    use crate::host::fake::{Asked, Fake};
    use crate::programs::Git;

    const WORK: WorkNumber = WorkNumber(1);

    /// The local host, saying what `run_tests` says as this repository's file beside the flows has it.
    async fn answered(repo: &Repo, name: &str) -> String {
        answered_with(repo, name, "", &[]).await
    }

    /// The tool's answer to this input, the check being given these variables of the engine's environment.
    async fn answered_with(repo: &Repo, name: &str, input: &str, env: &[String]) -> String {
        let host = repo.local().giving(Swap::new(env.to_vec()));
        answered_on(&host, repo, name, input).await
    }

    /// The tool's answer to this input on this host.
    async fn answered_on(host: &impl Host, repo: &Repo, name: &str, input: &str) -> String {
        answered_locking(host, repo, name, input, &Locking::none(), true).await
    }

    /// The tool's answer to this input on this host, a request for the lock files running these commands, from a cell
    /// that may change the branch where `may_change` says it may.
    async fn answered_locking(
        host: &impl Host,
        repo: &Repo,
        name: &str,
        input: &str,
        locking: &Locking,
        may_change: bool,
    ) -> String {
        answer_with_stop(host, repo, name, input, locking, may_change, &mut Stop::never()).await
    }

    pub(crate) async fn answer_with_stop(
        host: &impl Host,
        repo: &Repo,
        name: &str,
        input: &str,
        locking: &Locking,
        may_change: bool,
        stop: &mut Stop,
    ) -> String {
        let place = repo.place(WORK);
        let branch = Branch {
            work: WORK,
            item: store::ItemNumber(36),
            title: "Greet the user",
            about: "",
            place: &place,
            continues: None,
            batch: true,
        };
        let call = Call {
            id: HaltId(1),
            name,
            input,
            locking,
            may_change,
            batches: false,
            kept: &work::Work::default(),
        };
        let said = said();
        let told = Told {
            said: &said,
            tools: &["query", "run_tests"],
        };
        match answer(host, &repo.project, &branch, &told, &call, &Mutex::new(()), stop).await {
            Answer::Result(result) => result,
            Answer::Withdrawn => panic!("nothing withdrew it"),
            Answer::Held(_) => panic!("nothing held it"),
        }
    }

    #[test]
    fn a_result_longer_than_its_tool_s_words_allow_is_given_cut_with_its_size_its_file_and_one_within_it_whole() {
        let words = ResultGiven {
            bound: 40,
            cut: "(Cut: {given} of {size} bytes; whole in {file}.)".to_string(),
            cut_each: "(Each cut: {size} bytes whole in {file}.)".to_string(),
        };
        let long = format!("{}é{}", "a".repeat(39), "b".repeat(60));
        // The 40th byte is inside a character, so the cut is before it.
        let size = long.len();
        assert_eq!(
            cut(&long, long.len(), false, Some(&words), "/t/1.txt"),
            format!("{}\n\n(Cut: 39 of {size} bytes; whole in /t/1.txt.)", "a".repeat(39))
        );
        let short = "b".repeat(40);
        assert_eq!(cut(&short, short.len(), false, Some(&words), "/t/1.txt"), short);
        // The size is the bytes the record holds, the whitespace at its end among them.
        let padded = format!("{}\n\n\n", "c".repeat(41));
        let said = format!("(Cut: 40 of {} bytes;", padded.len());
        assert!(cut(&padded, padded.len(), false, Some(&words), "/t/1.txt").contains(&said));
        // A tool whose words give no bound is given whole, its end of whitespace left off.
        assert_eq!(cut(&format!("{long}\n"), long.len() + 1, false, None, "/t/1.txt"), long);
    }

    /// A test that failed, as a result of `run_tests` says it, saying `said`, in the words of the repository's file.
    fn failed_saying(tool: &Tool, name: &str, said: &str) -> String {
        let words = tool.result.as_ref().expect("run_tests says a result");
        let line = fill(&words.test, &[("name", name), ("became", &words.failed), ("time", "")]);
        format!(
            "{line}\n{}",
            fill(&words.output, &[("said", &flow::system::fenced(said))])
        )
    }

    pub(crate) const MIXED_REQUEST: &str =
        r#"{"checks":["lint","all-rust-tests"],"tests":["tests::red","tests::green"],"workflows":["report.yml"]}"#;
    pub(crate) const CHECK_CONCLUSION: &str = "1 of the 2 checks passed";
    pub(crate) const WORKFLOW_REPORT: &str = "error: Example.lean:102:66: Application type mismatch";
    pub(crate) const OMITTED_CHECK_DETAIL: &str = "the middle of the ordinary check output";

    pub(crate) fn mixed_result(tool: &Tool) -> (String, String) {
        let result = tool.result.as_ref().unwrap();
        let output = |text: &str| fill(&result.output, &[("said", &flow::system::fenced(text))]);
        let padding = "Ordinary check detail with the entire line available in the saved output.\n".repeat(140);
        let detail = format!("{padding}{OMITTED_CHECK_DETAIL}\n{padding}");
        let ordinary = format!(
            "The fast workflow ran on the commit abc (https://github.example/actions/runs/41): {CHECK_CONCLUSION}.\n\n{}\n- all-rust-tests: passed\n\n\
             The tests that did not pass:\n- tests::red: failed\n\nThe tests that passed:\n- tests::green: passed",
            (0..6)
                .map(|i| format!("- lint part {i}: failed (failure)\n{}", output(&detail)))
                .collect::<Vec<_>>()
                .join("\n")
        );
        let workflow = format!(
            "The workflow report.yml ran on the commit abc (https://github.example/actions/runs/42): GitHub reports success.\n\
             - report: passed\n  The step that began with the line Run ./report printed:\n{}\n\
             - check-ref: passed\n  Its steps:\n    - Run actions/checkout@v7: passed in 2 s",
            output(&format!("Running Lean\n{WORKFLOW_REPORT}"))
        );
        (ordinary, workflow)
    }

    #[tokio::test]
    async fn a_long_ordinary_check_result_leaves_room_for_a_named_workflow_report() {
        let temp = tempfile::tempdir().unwrap();
        let mut tools = bounded();
        tools.get_mut(RUN_TESTS).unwrap().given.as_mut().unwrap().bound = 20_000;
        let (ordinary, workflow) = mixed_result(&tools[RUN_TESTS]);
        let result = format!("{ordinary}\n\n{workflow}");
        let call = HaltId(1);
        let mut work = work::Work::default();
        work.results.insert(call, result.clone().into());
        work.halts.insert(
            call,
            work::Halt::Asked(work::Ask::Tool {
                name: RUN_TESTS.into(),
                input: MIXED_REQUEST.into(),
            }),
        );
        let shown = given(&work, &tools, &results_words(), temp.path(), [call]);
        let shown = &shown[&call].full;
        assert!(shown.contains(CHECK_CONCLUSION));
        assert!(
            shown.contains(WORKFLOW_REPORT),
            "the ordinary output hid the diagnostic after the progress line"
        );
        let detail = shown.find("Ordinary check detail").expect("there is room for details");
        for status in [
            "- all-rust-tests: passed",
            "    - Run actions/checkout@v7: passed in 2 s",
        ] {
            assert!(
                shown.find(status).is_some_and(|at| at < detail),
                "detail hid or preceded {status}"
            );
        }
        let (body, notice) = shown.rsplit_once("\n\n").unwrap();
        assert!(body.len() <= 20_000 && notice.contains("is in the file"));
        keep_wholes(&work, &tools, temp.path(), [call]).await.unwrap();
        assert_eq!(std::fs::read_to_string(temp.path().join("1.txt")).unwrap(), result);

        let check_only = work_with(&ordinary, "{}");
        let shown = given(&check_only, &tools, &results_words(), temp.path(), [call]);
        let shown = &shown[&call].full;
        let (body, _) = shown.rsplit_once("\n\n").unwrap();
        let original = tools[RUN_TESTS].shortened(&ordinary);
        assert_eq!(body, &original[..20_000]);
    }

    #[test]
    fn a_mixed_request_keeps_the_diagnostic_when_its_log_tail_needs_a_wide_fence() {
        let tools = bounded();
        let tool = &tools[RUN_TESTS];
        let (ordinary, workflow) = mixed_result(tool);
        let report = format!("Running Lean\n{WORKFLOW_REPORT}");
        for (tail, omitted) in [
            ("`".repeat(10_000), "1 lines, 10001 bytes"),
            (
                format!("{}\n{}\n{}", "x".repeat(4_100), "y".repeat(1_900), "`".repeat(1_970)),
                "3 lines, 7973 bytes",
            ),
        ] {
            let wide = flow::system::fenced(&format!("{report}\n{tail}"));
            let workflow = workflow.replace(&flow::system::fenced(&report), &wide);
            let (shown, _) = tool.push_preview(&format!("{ordinary}\n\n{workflow}"), 20_000).unwrap();
            assert!(shown.len() <= 20_000);
            assert!(shown.contains(CHECK_CONCLUSION));
            let detail = shown.find("Ordinary check detail").expect("there is room for details");
            let expected = flow::system::fenced(&format!("{report}\n[{omitted} of what it said are left out]"));
            assert!(
                shown[..detail].contains(&expected),
                "the wide tail displaced the named report's diagnostic ({omitted} expected)"
            );
        }
    }

    #[test]
    fn long_workflow_logs_yield_room_for_each_complete_first_report() {
        let tools = bounded();
        let tool = &tools[RUN_TESTS];
        let long = "More detail in the workflow report.\n".repeat(150);
        let checkout = format!("##[error]{}repository not found", "remote location ".repeat(220));
        let mut whole = (0..5).map(|i| format!(
            "The workflow report-{i}.yml ran on the commit abc (https://github.example/actions/runs/{i}): GitHub reports success.\n\
             - report: passed\n  The step that began with the line Run ./report printed:\n  What it said:\n\x60\x60\x60\nReport {i} is ready\n{long}\x60\x60\x60\n"
        )).collect::<String>();
        whole.push_str(&format!(
            "The workflow checkout.yml ran on the commit abc (https://github.example/actions/runs/99): GitHub reports failure.\n\
             - checkout: failed (failure)\n  The failed checkout step Run actions/checkout@v7 printed:\n  What it said:\n\x60\x60\x60\n{checkout}\n\x60\x60\x60"
        ));
        let (shown, _) = tool.push_preview(&whole, 20_000).unwrap();
        assert!(shown.len() <= 20_000);
        assert!((0..5).all(|i| shown.contains(&format!("Report {i} is ready"))));
        assert!(
            shown.contains(&checkout),
            "long details crowded out a complete first diagnostic"
        );
    }

    #[test]
    fn one_workflow_step_shares_its_output_limit_across_the_excerpt() {
        let tools = bounded();
        let tool = &tools[RUN_TESTS];
        let words = tool.result.as_ref().unwrap();
        let log = |body: &str| fill(&words.output, &[("said", &flow::system::fenced(body))]);
        let first_line = "!".repeat(3_000);
        let more = "~".repeat(5_000);
        let other = "Another step's output\n".repeat(250);
        let whole = format!(
            "The workflow report.yml ran on the commit abc (https://github.example/actions/runs/42): GitHub reports success.\n\
             - report: passed\n  The step that began with the line Run ./report printed:\n{}\n{}",
            log(&format!("{first_line}\n{more}")),
            (0..5)
                .map(|i| format!(
                    "  The step that began with the line Run step-{i} printed:\n{}",
                    log(&other)
                ))
                .collect::<Vec<_>>()
                .join("\n")
        );
        let (shown, _) = tool.push_preview(&whole, 20_000).unwrap();
        assert!(shown.contains(&first_line));
        let bytes = shown.bytes().filter(|byte| matches!(byte, b'!' | b'~')).count();
        assert!(
            bytes <= words.output_bytes,
            "one step used {bytes} bytes of the excerpt"
        );
    }

    #[test]
    fn ordinary_test_results_keep_their_list_headings() {
        let tools = bounded();
        let tool = &tools[RUN_TESTS];
        let (ordinary, workflow) = mixed_result(tool);
        let (shown, _) = tool.push_preview(&format!("{ordinary}\n\n{workflow}"), 20_000).unwrap();
        assert!(
            shown.contains("The tests that did not pass:\n- tests::red: failed"),
            "failed test lost its list heading"
        );
        assert!(
            shown.contains("The tests that passed:\n- tests::green: passed"),
            "passed test lost its list heading"
        );
    }

    #[test]
    fn a_first_report_uses_the_space_left_after_its_job_heading() {
        let tools = bounded();
        let tool = &tools[RUN_TESTS];
        let name = "long workflow job name ".repeat(6);
        let summary = format!(
            "The workflow report.yml ran on the commit abc (https://github.example/actions/runs/42): GitHub reports success.\n\
             - {name}: passed\n  Its steps:\n    - Run ./report: passed in 2 s\n\
             The step that began with the line Run ./report printed:\n  What it said:\n\x60\x60\x60\nRunning Lean\n{WORKFLOW_REPORT}\n\x60\x60\x60\n"
        ).replace("\nThe step", "\n  The step");
        let whole = format!(
            "{summary}  The step that began with the line Run ./more printed:\n  What it said:\n\x60\x60\x60\n{}\x60\x60\x60",
            "More report detail\n".repeat(50)
        );
        let (shown, _) = tool.push_preview(&whole, summary.len()).unwrap();
        assert_eq!(shown, summary, "the full first report and status fit together");
    }

    #[test]
    fn a_log_or_step_status_is_omitted_if_its_job_heading_cannot_fit() {
        let tools = bounded();
        let tool = &tools[RUN_TESTS];
        let name = "the longer job ".repeat(60);
        let whole = format!(
            "The fast workflow ran on the commit abc (https://github.example/actions/runs/41): {CHECK_CONCLUSION}.\n\
             - lint: failed (failure)\n  What it said:\n\x60\x60\x60\na lint error\n\x60\x60\x60\n\
             - {name}: passed\n  What it said:\n\x60\x60\x60\na different ordinary job's log\n\x60\x60\x60\n\n\
             The workflow report.yml ran on the commit abc (https://github.example/actions/runs/42): GitHub reports success.\n\
             - report: passed\n  The step that began with the line Run ./report printed:\n  What it said:\n\x60\x60\x60\n{WORKFLOW_REPORT}\n\x60\x60\x60\n\
             - {name}: passed\n  Its steps:\n    - Run actions/checkout@v7: passed in 2 s"
        );
        let (shown, _) = tool.push_preview(&whole, 700).unwrap();
        assert!(shown.contains(WORKFLOW_REPORT));
        assert!(
            !shown.contains("a different ordinary job's log"),
            "an orphan log was shown: {shown}"
        );
        assert!(
            !shown.contains("Run actions/checkout@v7: passed"),
            "an orphan step was shown: {shown}"
        );
    }

    // What each test that failed said is given in the bytes the tool's words allow, so that one test does not take the
    // room of the others, and the whole is what the records hold. A result that the cuts bring under the bound of the
    // result is given with no cut at its bound, but with words saying that what a test said is cut and where the whole
    // is, a file that holds it; a result that is longer still is given cut at its bound, the words after it saying how
    // many bytes the whole result has and where it is, and the file holds the whole.
    #[tokio::test]
    async fn a_result_is_given_with_what_each_test_said_cut_and_then_cut_at_its_bound_where_it_is_still_longer() {
        let temp = tempfile::tempdir().unwrap();
        let dir = files_dir(temp.path(), TAG, WORK);
        let mut tools = bounded();
        let run_tests = tools.get_mut(RUN_TESTS).expect("run_tests is among the tools");
        run_tests.given.as_mut().expect("run_tests is given cut").bound = 20_000;
        let tool = tools[RUN_TESTS].clone();
        let words = tool.result.clone().expect("run_tests says a result");
        // What one test says is over ten times what the words give of a test, so that it is cut, and ten tests cut are
        // still longer than the bound of the result.
        let long = (0..4_000).map(|n| format!("state {n:06}\n")).collect::<String>();
        assert!(long.len() > 10 * words.output_bytes && 10 * words.output_bytes > 20_000);
        let one = format!(
            "{}\n{}\n{}",
            failed_saying(&tool, "tests::a", "a panicked"),
            failed_saying(&tool, "tests::b", long.trim_end()),
            failed_saying(&tool, "tests::c", "c panicked"),
        );
        let work = work_with(&one, "{}");
        let shown = given(&work, &tools, &results_words(), &dir, work.halts.keys().copied());
        let text = &shown[&HaltId(1)].full;
        let file = dir.join("1.txt");
        let each = format!(
            "(Some of what is said above is cut. The whole result, {} bytes, is in the file {}.)",
            one.len(),
            file.display()
        );
        assert_eq!(*text, format!("{}\n\n{each}", words.given(&one).trim_end()));
        assert!(
            text.len() < 3 * words.output_bytes && text.contains("c panicked"),
            "{} bytes",
            text.len()
        );
        assert!(!text.contains("The result is cut here"), "{text}");
        let held = wholes(&work, &tools, &dir, work.halts.keys().copied());
        assert_eq!(held.len(), 1, "the tool keeps its results, so a file holds the whole");
        assert_eq!(held[0].1, one);
        keep_wholes(&work, &tools, &dir, work.halts.keys().copied())
            .await
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            one,
            "the file the words name holds the whole result"
        );
        assert_eq!(
            *work.results[&HaltId(1)].read().expect("the text is held"),
            *one,
            "the records hold what each test said whole"
        );
        // A result in which no test said more than the words allow is given as it is, and has its file all the same:
        // the tool keeps its results, and a round given it as a sentence is told the file.
        let small = format!(
            "{}\n{}",
            failed_saying(&tool, "tests::a", "a panicked"),
            failed_saying(&tool, "tests::c", "c panicked")
        );
        let work = work_with(&small, "{}");
        assert_eq!(
            given(&work, &tools, &results_words(), &dir, work.halts.keys().copied())[&HaltId(1)].full,
            small.trim_end()
        );
        assert_eq!(
            wholes(&work, &tools, &dir, work.halts.keys().copied()),
            [(file.clone(), Cow::Borrowed(small.as_str()))]
        );
        // Ten such tests still bring the result past its bound: it is cut there, saying the whole it is the part of.
        let many = (0..10)
            .map(|n| failed_saying(&tool, &format!("tests::t{n}"), long.trim_end()))
            .collect::<Vec<_>>()
            .join("\n");
        let work = work_with(&many, "{}");
        let shown = given(&work, &tools, &results_words(), &dir, work.halts.keys().copied());
        let text = &shown[&HaltId(1)].full;
        let size = many.len();
        assert!(
            text.ends_with(&format!(
                "of its {size} bytes are given. The whole result is in the file {}.)",
                dir.join("1.txt").display()
            )),
            "{text}"
        );
        assert!(
            text.starts_with(&words.given(&many)[..100]) && text.len() < 20_000 + 1000,
            "{} bytes",
            text.len()
        );
        let wholes = wholes(&work, &tools, &dir, work.halts.keys().copied());
        assert_eq!(wholes.len(), 1);
        assert_eq!(wholes[0].1, many);
    }

    // What the step that failed a job printed is said as what a test said is, so it is given in the bytes the tool's
    // words allow too, an error in its middle left out of the message, and the file the words name holds the whole of
    // it, that error included. The records hold it whole.
    #[tokio::test]
    async fn a_failed_step_longer_than_the_words_allow_is_given_cut_as_a_test_s_output_is_and_its_file_holds_it_whole()
    {
        let temp = tempfile::tempdir().unwrap();
        let dir = files_dir(temp.path(), TAG, WORK);
        let mut tools = bounded();
        tools
            .get_mut(RUN_TESTS)
            .and_then(|tool| tool.given.as_mut())
            .expect("run_tests is given cut")
            .bound = 20_000;
        let tool = tools[RUN_TESTS].clone();
        let words = tool.result.clone().expect("run_tests says a result");
        let step: String = (0..3_000)
            .map(|n| match n {
                1_500 => "error: Proof.lean:12:3: the error in the middle of the step\n".to_string(),
                n => format!("Building stage {n:05}\n"),
            })
            .collect();
        assert!(step.len() > 10 * words.output_bytes && step.len() < 20_000 * 10);
        let job = fill(
            &words.job,
            &[
                ("name", "proof"),
                ("how", "failed (failure)"),
                ("time", ""),
                ("link", ""),
            ],
        );
        let said = format!(
            "{job}\n{}",
            fill(&words.output, &[("said", &flow::system::fenced(step.trim_end()))])
        );
        let work = work_with(&said, "{}");
        let shown = given(&work, &tools, &results_words(), &dir, work.halts.keys().copied());
        let text = &shown[&HaltId(1)].full;
        assert!(
            text.starts_with(&format!("{job}\n  What it said:\n```\nBuilding stage 00000\n")),
            "{text}"
        );
        assert!(
            text.contains("lines,") && text.contains("bytes of what it said are left out]"),
            "{text}"
        );
        assert!(
            !text.contains("the error in the middle of the step") && text.len() < 2 * words.output_bytes,
            "{} bytes",
            text.len()
        );
        assert!(text.contains("is in the file"), "{text}");
        keep_wholes(&work, &tools, &dir, work.halts.keys().copied())
            .await
            .unwrap();
        let file = std::fs::read_to_string(dir.join("1.txt")).unwrap();
        assert!(file.contains("error: Proof.lean:12:3: the error in the middle of the step\n"));
        assert_eq!(*work.results[&HaltId(1)].read().expect("the text is held"), *said);
    }

    // What the project's check command printed on the local host is said as what a failed test said is, so it is given
    // in the bytes the tool's words allow too, its last line, where the error is, kept and its middle left out, the
    // colours that were in it gone, and the file the words name holds the whole of it. The result is under its bound
    // once cut, so the words that follow it say that something above is cut. The records hold it whole.
    #[tokio::test]
    async fn what_a_local_check_printed_is_given_cut_as_a_test_s_output_is_and_its_file_holds_it_whole() {
        let repo = Repo::new("seq 1 4000; printf 'error: \\033[91mthe last line\\033[0m\\n'; exit 1");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let said = answered(&repo, RUN_TESTS).await;
        let temp = tempfile::tempdir().unwrap();
        let dir = files_dir(temp.path(), TAG, WORK);
        let mut tools = bounded();
        tools
            .get_mut(RUN_TESTS)
            .and_then(|tool| tool.given.as_mut())
            .expect("run_tests is given cut")
            .bound = 20_000;
        let words = tools[RUN_TESTS].result.clone().expect("run_tests says a result");
        assert!(said.contains("\n2000\n") && said.len() > 4 * words.output_bytes && said.len() < 20_000);
        assert!(
            said.starts_with("The check `seq 1 4000;") && said.ends_with("\nerror: the last line\n```"),
            "{said}"
        );
        let work = work_with(&said, "{}");
        let shown = given(&work, &tools, &results_words(), &dir, work.halts.keys().copied());
        let text = &shown[&HaltId(1)].full;
        assert!(text.contains("\n  What it said:\n```\n1\n2\n3\n"), "{text}");
        let each = format!(
            "(Some of what is said above is cut. The whole result, {} bytes, is in the file {}.)",
            said.len(),
            dir.join("1.txt").display()
        );
        assert!(
            text.ends_with(&each) && !text.contains("The result is cut here"),
            "{text}"
        );
        assert!(
            text.contains("\nerror: the last line\n```") && !text.contains("\n2000\n"),
            "its end is given and its middle is left out: {text}"
        );
        assert!(
            text.contains("bytes of what it said are left out]") && text.len() < 2 * words.output_bytes + 500,
            "{} bytes",
            text.len()
        );
        keep_wholes(&work, &tools, &dir, work.halts.keys().copied())
            .await
            .unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("1.txt")).unwrap(), said);
        assert_eq!(*work.results[&HaltId(1)].read().expect("the text is held"), *said);
    }

    /// A work that asked `run_tests` and `query` once each, with these results.
    fn work_with(tests: &str, query: &str) -> work::Work {
        let ask = |name: &str, input: &str| {
            work::Halt::Asked(work::Ask::Tool {
                name: name.to_string(),
                input: input.to_string(),
            })
        };
        let mut work = work::Work::default();
        work.halts.insert(HaltId(1), ask(RUN_TESTS, "{}"));
        work.halts.insert(HaltId(2), ask(QUERY, "{\"sql\": \"SELECT 1\"}"));
        work.results.insert(HaltId(1), tests.to_string().into());
        work.results.insert(HaltId(2), query.to_string().into());
        work
    }

    /// The words of the results as the flow has them.
    pub(crate) fn results_words() -> flow::agents::Results {
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../flow/agents/message/results.toml"
        ));
        toml::from_str(text).expect("the words of the results read")
    }

    /// The tools' files as the flow has them, `run_tests` given cut at 30 bytes and `query` at 20.
    fn bounded() -> BTreeMap<String, Tool> {
        let run_tests = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../flow/agents/tools/run_tests.toml"
        ));
        let mut run_tests: Tool = toml::from_str(run_tests).expect("the file of run_tests reads");
        run_tests.given.as_mut().expect("run_tests is given cut").bound = 30;
        let query = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../flow/agents/tools/query.toml"
        ));
        let mut query: Tool = toml::from_str(query).expect("the file of query reads");
        query.given_bytes = Some(20);
        BTreeMap::from([(RUN_TESTS.to_string(), run_tests), (QUERY.to_string(), query)])
    }

    #[tokio::test]
    async fn a_cut_result_is_kept_whole_in_a_file_the_message_names_outside_the_worktree() {
        let repo = Repo::new("true");
        let temp = tempfile::tempdir().unwrap();
        let dir = files_dir(temp.path(), TAG, WORK);
        let whole = format!("head\n{}\nthe last line\n", "a line of the result\n".repeat(10));
        let query = format!("{{\"rows\": [{}{{\"n\": 1}}]}}", "{\"n\": 1},".repeat(8));
        let work = work_with(&whole, &query);
        let tools = bounded();
        keep_wholes(&work, &tools, &dir, work.halts.keys().copied())
            .await
            .unwrap();
        let file = dir.join("1.txt");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            whole,
            "the file holds the whole result"
        );
        assert!(dir.join("2.txt").is_file(), "a cut query result has its file too");
        let given = given(&work, &tools, &results_words(), &dir, work.halts.keys().copied());
        assert!(
            given[&HaltId(1)].full.contains(&file.display().to_string()),
            "{}",
            given[&HaltId(1)].full
        );
        assert!(!given[&HaltId(1)].full.contains("the last line"), "the message is cut");
        let cut: serde_json::Value = serde_json::from_str(&given[&HaltId(2)].full).unwrap();
        assert_eq!(cut["cut"]["file"], dir.join("2.txt").display().to_string());
        // Nothing of it is in the data directory the works' worktrees are in.
        assert!(!file.starts_with(&repo.data) && !file.starts_with(&repo.place(WORK).dir));
    }

    // A result the records keep as a place in a datum's version is read from there: the message gives it, and its file
    // holds it, as they do the same result kept as text. Fails where a round or a file gets the place, or other bytes
    // of the version.
    #[tokio::test]
    async fn a_result_a_datum_holds_is_given_and_filed_as_one_kept_as_text() {
        let temp = tempfile::tempdir().unwrap();
        let dir = files_dir(temp.path(), TAG, WORK);
        let whole = format!("head\n{}\nthe last line\n", "a line of the result\n".repeat(10));
        let plain = work_with(&whole, "{}");
        let mut pointed = work_with(&whole, "{}");
        let block = decide::BlockId::from("test_runs");
        let at = decide::Seq(3);
        let content = format!("Call 1. It gave:\n{whole}");
        pointed.contents.insert((block.clone(), at), content.as_str().into());
        let from = content.len() - whole.len();
        let gave = work::Gave::Within {
            block,
            at,
            from,
            len: whole.len(),
        };
        pointed.results.remove(&HaltId(1));
        pointed.results.insert(HaltId(1), gave.kept().into());
        let tools = bounded();
        let calls = || [HaltId(1)];
        assert_eq!(
            given(&pointed, &tools, &results_words(), &dir, calls()),
            given(&plain, &tools, &results_words(), &dir, calls())
        );
        keep_wholes(&pointed, &tools, &dir, calls()).await.unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("1.txt")).unwrap(), whole);
    }

    // A result's file is written for the round it is given to alone: the files of the calls a round is given are
    // written, and those of the work's other calls are not; and a call whose text the work no longer holds has none.
    // Fails where every result the work had is written again for each round, or a file is written of a text the work
    // no longer holds.
    #[tokio::test]
    async fn the_files_of_the_cut_results_a_round_is_given_are_written_and_no_other() {
        let temp = tempfile::tempdir().unwrap();
        let dir = files_dir(temp.path(), TAG, WORK);
        let whole = format!("head\n{}\nthe last line\n", "a line of the result\n".repeat(10));
        let query = format!("{{\"rows\": [{}{{\"n\": 1}}]}}", "{\"n\": 1},".repeat(8));
        let mut work = work_with(&whole, &query);
        let tools = bounded();
        assert_eq!(
            wholes(&work, &tools, &dir, work.halts.keys().copied()).len(),
            2,
            "the tests' result is kept, and the query's is cut"
        );
        keep_wholes(&work, &tools, &dir, [HaltId(2)]).await.unwrap();
        assert!(
            dir.join("2.txt").is_file(),
            "the file of the call the round is given is written"
        );
        assert!(
            !dir.join("1.txt").exists(),
            "the file of a call the round is not given is not"
        );
        work.results.remove(&HaltId(1));
        keep_wholes(&work, &tools, &dir, [HaltId(1)]).await.unwrap();
        assert!(
            !dir.join("1.txt").exists(),
            "a result the work no longer holds has no file"
        );
    }

    // A result of a tool that keeps its results is written to its file whether a message gives it whole or not, and is
    // given the sentence that names that file where the round's results leave it out; a result of a tool that keeps
    // none, given whole, has no file, and is told to be asked for again, unless its call read the project's host, which
    // asking again would read again: that one is written to its file and named by it. Fails where a result that can be
    // worked out again is written to a file, or where a sentence names a file that is not written.
    #[tokio::test]
    async fn a_result_of_a_tool_that_keeps_its_results_has_its_file_and_one_worked_out_again_has_none() {
        let temp = tempfile::tempdir().unwrap();
        let dir = files_dir(temp.path(), TAG, WORK);
        let mut work = work_with("short", "{\"rows\": []}");
        let words = results_words();
        keep_wholes(&work, &bounded(), &dir, work.halts.keys().copied())
            .await
            .unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("1.txt")).unwrap(), "short");
        assert!(!dir.join("2.txt").exists(), "the query's result is worked out again");
        let shown = given(&work, &bounded(), &words, &dir, work.halts.keys().copied());
        assert_eq!(shown[&HaltId(1)].full, "short");
        let file = dir.join("1.txt").display().to_string();
        let left_out = fill(&words.left_out, &[("size", "5"), ("file", &file)]);
        assert_eq!(shown[&HaltId(1)].left_out, left_out);
        let not_given = fill(&words.not_given, &[("most", &words.bytes.to_string())]);
        assert_eq!(shown[&HaltId(2)].left_out, not_given);
        // The query read what the records hold nowhere else.
        work.brought.insert(HaltId(2), ());
        keep_wholes(&work, &bounded(), &dir, [HaltId(2)]).await.unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("2.txt")).unwrap(), "{\"rows\": []}");
        let shown = given(&work, &bounded(), &words, &dir, [HaltId(2)]);
        let file = dir.join("2.txt").display().to_string();
        let left_out = fill(&words.left_out, &[("size", "12"), ("file", &file)]);
        assert_eq!(shown[&HaltId(2)].left_out, left_out);
    }

    #[tokio::test]
    async fn the_sweep_removes_old_result_files_and_no_works_directory_nor_an_agents_own_file() {
        let temp = tempfile::tempdir().unwrap();
        let results = files_dir(temp.path(), TAG, WorkNumber(1));
        let own = work_dir(temp.path(), TAG, WorkNumber(1)).join("fix.py");
        let empty = work_dir(temp.path(), TAG, WorkNumber(2));
        std::fs::create_dir_all(&results).unwrap();
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::write(results.join("1.txt"), "x").unwrap();
        std::fs::write(&own, "x").unwrap();
        let root = works_dir(temp.path(), TAG);
        let now = std::time::SystemTime::now();
        sweep(&root, now).await;
        assert!(results.join("1.txt").is_file(), "young files stay");
        let later = now + std::time::Duration::from_secs((KEPT_DAYS + 1) * 24 * 3600);
        sweep(&root, later).await;
        assert!(!results.join("1.txt").exists(), "an old result goes");
        assert!(own.is_file(), "what an agent wrote stays");
        assert!(empty.is_dir(), "a work's directory stays, empty or not");
    }

    /// What the tools say, in words of the shape the files beside the flows give them and unlike what they say, so that
    /// a result in these words is read from them and from no text of the code.
    pub(super) fn said() -> Said {
        Said {
            unreadable: Some("The request cannot be read: {error}".to_string()),
            could_not: "No check ran ({why}).".to_string(),
            withdrawn: "Dropped, no answer came.".to_string(),
            no_such_tool: "{name} is no tool here; the tools are {tools}.".to_string(),
            lock: lock_said(),
            version: None,
        }
    }

    /// What the tools say of a request for the lock files, in words that are the files' own in no place but the ones
    /// they fill, so that a result in them is read from them.
    pub(super) fn lock_said() -> LockWords {
        let words = |text: &str| text.to_string();
        LockWords {
            not_its_to_change: words("LOCK-NOT-ITS-TO-CHANGE"),
            none_declared: words("LOCK-NONE-DECLARED"),
            commit_named: words("LOCK-COMMIT-NAMED"),
            testing_unfinished: words("LOCK-TESTING-UNFINISHED"),
            restore_owed: words("LOCK-RESTORE-OWED {files}"),
            restore_unlooked: words("LOCK-RESTORE-UNLOOKED"),
            not_on_branch: words("LOCK-NOT-ON-BRANCH {dir} {at} {branch}"),
            merging: words("LOCK-MERGING"),
            uncommitted: words("LOCK-UNCOMMITTED\n{changes}"),
            declared_changed: words("LOCK-DECLARED-CHANGED\n{files}"),
            failed: words("LOCK-FAILED {command} ({status}) {said}"),
            could_not: words("LOCK-COULD-NOT {command} {why}"),
            standing: words("LOCK-STANDING {commit}"),
            untracked: words("LOCK-UNTRACKED\n{files}"),
        }
    }

    // The engine starts only where the tool's file says what it tells of a check that could not be run: where the file
    // has none, or an empty one, it is refused naming the file and the key.
    #[test]
    fn a_tool_file_without_the_words_for_a_check_that_could_not_be_run_is_refused_naming_its_file() {
        let beside = repo_flows::beside();
        for (what, words) in [("missing", None), ("empty", Some(" ".to_string()))] {
            let mut beside = beside.clone();
            beside.tools.get_mut(RUN_TESTS).unwrap().could_not_check = words;
            let refused = Said::of(&beside).expect_err(what);
            assert!(refused.contains("run_tests.toml"), "{what}: {refused}");
            assert!(refused.contains("could_not_check"), "{what}: {refused}");
        }
    }

    // The engine starts only where the tool's file says what it tells of a run that cannot be had: where the file has
    // none, it is refused naming the file and the table.
    #[test]
    fn a_tool_file_without_the_words_for_a_run_that_cannot_be_had_is_refused_naming_its_file() {
        let mut beside = repo_flows::beside();
        beside.tools.get_mut(RUN_TESTS).unwrap().run = None;
        let refused = Said::of(&beside).expect_err("refused");
        assert!(refused.contains("run_tests.toml"), "{refused}");
        assert!(refused.contains("[run]"), "{refused}");
    }

    // Each sentence the files say of a run that cannot be had, and of a worktree off the work's branch, holds the places
    // the engine fills it with, and says nothing of the check where its reader is not the check.
    #[test]
    fn the_words_of_a_run_that_cannot_be_had_and_of_a_worktree_off_the_branch_hold_their_places() {
        let beside = repo_flows::beside();
        let tool = &beside.tools[RUN_TESTS];
        let run = tool.run.as_ref().expect("the file says it");
        let places = |text: &str| -> Vec<String> {
            let mut places: Vec<String> = flow::agents::pieces(text)
                .into_iter()
                .filter_map(|piece| match piece {
                    flow::agents::Piece::Place(name) => Some(name.to_string()),
                    flow::agents::Piece::Text(_) => None,
                })
                .collect();
            places.sort();
            places.dedup();
            places
        };
        let said: [(&str, &str, &[&str]); 10] = [
            (
                "dispatch_refused",
                run.dispatch_refused.as_str(),
                &["commit", "main", "why", "workflow"],
            ),
            ("not_listed", run.not_listed.as_str(), &["commit", "waited", "workflow"]),
            (
                "no_runner",
                run.no_runner.as_str(),
                &["commit", "runner", "url", "waited", "workflow"],
            ),
            (
                "runner_unknown",
                run.runner_unknown.as_str(),
                &["commit", "runner", "url", "waited", "why", "workflow"],
            ),
            (
                "no_runner_yet",
                run.no_runner_yet.as_str(),
                &["commit", "runner", "workflow"],
            ),
            ("runs_unknown_began", run.runs_unknown_began.as_str(), &["workflow"]),
            (
                "runs_window_passed",
                run.runs_window_passed.as_str(),
                &["most", "since", "workflow"],
            ),
            (
                "artifact_unreadable",
                run.artifact_unreadable.as_str(),
                &["name", "why"],
            ),
            ("artifact_missing", run.artifact_missing.as_str(), &["name"]),
            (
                "artifact_not_fetched",
                run.artifact_not_fetched.as_str(),
                &["name", "why"],
            ),
        ];
        for (key, text, expected) in said {
            assert_eq!(places(text), expected, "run.{key}: {text}");
        }
        let github = tool.github.as_ref().expect("the file says it");
        let lock = tool.lock.as_ref().expect("the file says it");
        for (key, text) in [
            ("github.not_on_branch", &github.not_on_branch),
            ("lock.not_on_branch", &lock.not_on_branch),
        ] {
            assert_eq!(places(text), ["at", "branch", "dir"], "{key}: {text}");
        }
        for (key, text) in [
            ("github.not_on_branch", &github.not_on_branch),
            ("lock.not_on_branch", &lock.not_on_branch),
        ] {
            assert!(!text.contains("check"), "{key}: {text}");
        }
    }

    // What the tools say comes from the files of this repository's flows.
    #[test]
    fn the_files_beside_the_flows_give_the_tools_every_sentence() {
        let beside = repo_flows::beside();
        let said = Said::of(&beside).expect("the tool's file says it");
        let (unreadable, could_not) = (said.unreadable.unwrap(), said.could_not);
        assert!(
            unreadable.contains("{error}") && could_not.contains("{why}"),
            "{unreadable} {could_not}"
        );
        assert!(said.no_such_tool.contains("{name}") && said.no_such_tool.contains("{tools}"));
        assert!(said.withdrawn.starts_with("Withdrawn: "), "{}", said.withdrawn);
        // The words the other tests give the tools are not these, so that a test that reads a result in them is read
        // from the words it is given.
        let fixture = tests::said();
        assert_ne!(fixture.could_not, said_of_files().could_not);
        assert_ne!(fixture.withdrawn, said_of_files().withdrawn);
        assert_ne!(fixture.no_such_tool, said_of_files().no_such_tool);
    }

    fn said_of_files() -> Said {
        let beside = repo_flows::beside();
        Said::of(&beside).expect("the tool's file says it")
    }

    // The tools say what the files hold whatever that is: words changed in the files are the words of the results.
    #[test]
    fn the_tools_say_the_words_of_the_files_whatever_they_are() {
        let mut beside = repo_flows::beside();
        beside.halts.withdrawn = "word one".to_string();
        beside.halts.no_such_tool = "word two {name} {tools}".to_string();
        beside.tools.get_mut(RUN_TESTS).unwrap().could_not_check = Some("word three {why}".to_string());
        let said = Said::of(&beside).expect("the tool's file says it");
        assert_eq!(said.withdrawn, "word one");
        assert_eq!(said.no_such_tool, "word two {name} {tools}");
        assert_eq!(said.could_not, "word three {why}");
    }

    #[tokio::test]
    async fn the_tests_say_whether_they_passed_with_what_they_said() {
        let repo = Repo::new("echo all is well");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        assert_eq!(
            answered(&repo, RUN_TESTS).await,
            "The check `echo all is well` passed.\n  What it said:\n```\nall is well\n```"
        );
        let failing = Repo::new("echo it broke; exit 2");
        git::start(&failing.project, &failing.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let said = answered(&failing, RUN_TESTS).await;
        assert!(said.starts_with("The check `echo it broke; exit 2` failed ("), "{said}");
        assert!(said.ends_with("\n  What it said:\n```\nit broke\n```"), "{said}");
    }

    #[tokio::test]
    async fn what_the_tests_said_is_given_whole_to_be_kept_whole() {
        let repo = Repo::new("seq 1 3000");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let said = answered(&repo, RUN_TESTS).await;
        assert!(
            said.contains("\n1\n2\n3\n") && said.ends_with("\n2999\n3000\n```"),
            "{said}"
        );
    }

    #[tokio::test]
    async fn the_tests_are_given_of_the_engines_environment_only_what_the_agents_are() {
        // Cargo gives the tests' process this variable, which no agent is given unless the settings name it: the
        // token for GitHub is one such.
        assert!(std::env::var("CARGO_PKG_NAME").is_ok(), "cargo runs the tests");
        let repo = Repo::new("env");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let said = answered(&repo, RUN_TESTS).await;
        assert!(said.contains("\nHOME=") || said.contains(":\nHOME="), "{said}");
        assert!(!said.contains("CARGO_PKG_NAME="), "{said}");
        let named = answered_with(&repo, RUN_TESTS, "", &["CARGO_PKG_NAME".to_string()]).await;
        assert!(named.contains("CARGO_PKG_NAME=carry"), "{named}");
    }

    #[tokio::test]
    async fn a_tool_the_engine_does_not_have_is_none_and_the_old_checks_are_gone() {
        let repo = Repo::new("true");
        for name in ["ci", "check", "check_before"] {
            assert_eq!(
                answered(&repo, name).await,
                format!("{name} is no tool here; the tools are query, run_tests.")
            );
        }
    }

    #[tokio::test]
    async fn tests_with_no_worktree_say_so() {
        let repo = Repo::new("true");
        let said = answered(&repo, RUN_TESTS).await;
        // The commit to run is read from the worktree before the command begins, so the command is never started: the
        // tool says no check ran, as it does for every host, and not that the project's command could not be run.
        assert!(said.starts_with("No check ran (the work has no worktree"), "{said}");
    }

    #[tokio::test]
    async fn withdrawn_tests_are_stopped_where_they_run() {
        let mut repo = Repo::new("true");
        // The tests are withdrawn once their command runs, which the command says by a file.
        let runs = repo.data.join("runs");
        repo.check = format!("touch '{}'; exec sleep 30", runs.display());
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let held: Held<u8, ()> = Held::new();
        let mut stop = held.hold(1, ()).expect("held");
        let began = Instant::now();
        let withdrawing = async {
            crate::git::tests::appears(&runs).await;
            assert!(held.stop(1, ()).is_none(), "what runs it is told to stop");
        };
        let host = repo.local();
        let place = repo.place(WORK);
        let branch = Branch {
            work: WORK,
            item: store::ItemNumber(36),
            title: "Greet the user",
            about: "",
            place: &place,
            continues: None,
            batch: false,
        };
        let locking = Locking::none();
        let call = Call {
            id: HaltId(1),
            name: RUN_TESTS,
            input: "",
            locking: &locking,
            may_change: true,
            batches: false,
            kept: &work::Work::default(),
        };
        let said = said();
        let told = Told {
            said: &said,
            tools: &["query", "run_tests"],
        };
        let repository = Mutex::new(());
        let asked = answer(&host, &repo.project, &branch, &told, &call, &repository, &mut stop);
        let (answer, ()) = tokio::join!(asked, withdrawing);
        assert!(matches!(answer, Answer::Withdrawn));
        assert!(began.elapsed() < Duration::from_secs(20), "the command was stopped");
    }

    /// A call of `run_tests` of the work, as the loop makes it.
    pub(crate) fn run_tests_call() -> ToolCall {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/real/flow");
        let has = flow::Has {
            sources: ["tree", "main", "running"].map(str::to_string).into(),
            acts: ["start", "check", "merge"].map(str::to_string).into(),
            ..Default::default()
        };
        let flow = flow::compile(&flow::read(&dir).unwrap(), &has).unwrap();
        let first = store::First {
            title: "向用户问好".to_string(),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        ToolCall {
            work: WORK,
            flow: Arc::new(flow),
            run: decide::RunId(1),
            call: HaltId(2),
            name: RUN_TESTS.to_string(),
            input: String::new(),
            item: store::Item::new(store::ItemNumber(1), work::Time(0), first, Vec::new()),
            kept: Arc::new(work::Work::default()),
            measurement: None,
            test_time: None,
            fast_medians: Arc::default(),
            fast_usual: Arc::default(),
            queue_lines: Arc::default(),
            red_on_main: Vec::new(),
            red_checks_on_main: Vec::new(),
            built_on: None,
            machine_faults: Vec::new(),
            turns_without_end: Vec::new(),
            ended_turns: Vec::new(),
        }
    }

    // The pull request the tool brings up to date is named as the work's merge is: by the work's number before the work
    // wrote a name for it, and never by the title of its item, which is in the owner's language. The host is asked by
    // the call, which it finds what it ran for again by after the engine started again.
    #[tokio::test]
    async fn the_host_is_asked_by_the_call_and_given_the_name_of_the_works_merge_never_its_items_title() {
        let repo = Repo::new("true");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let host = Fake::new("unused").runs("The tests passed.");
        let tools = Tools::new(
            host,
            repo.project.clone(),
            repo.data.clone(),
            TAG.to_string(),
            Arc::new(Mutex::new(())),
            Querying::new(Limits::FIXED, None, &repo.data, ""),
            said(),
        );
        let call = run_tests_call();
        let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
        tools.call(call, CallReply::new(WORK, HaltId(2), to));
        said.recv().await.expect("the call is answered");
        assert_eq!(tools.inner.host.titles(), ["Work W1"]);
        assert_eq!(tools.inner.host.askings(), [Asking::Call(HaltId(2))]);
    }

    // The records keep what came of each `query`, which only the call of the tool knows: its answer is handed to the loop
    // with it. Fails where a call of `query` hands back its words alone, or says a failed query answered, or keeps no
    // table it read. A store on disk and two queries, well under a second.
    #[tokio::test]
    async fn a_call_of_query_hands_back_whether_it_failed_and_what_it_read_with_its_answer() {
        let repo = Repo::new("true");
        let _store = store::Store::open(repo.data.join(store::FILE)).unwrap();
        let words = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../flow/agents/tools/query.toml"
        ));
        let tool: Tool = toml::from_str(words).expect("the file of query reads");
        let tools = Tools::new(
            Fake::new("unused"),
            repo.project.clone(),
            repo.data.clone(),
            TAG.to_string(),
            Arc::new(Mutex::new(())),
            Querying::new(Limits::FIXED, Some(&tool), &repo.data, store::SCHEMA),
            said(),
        );
        // Each query is a call of its own: a call already answered is not carried out again.
        for (id, sql, failed, reads) in [
            (HaltId(2), "SELECT number FROM items", false, r#"{"items":["number"]}"#),
            (HaltId(3), "SELECT FROM", true, "{}"),
        ] {
            let mut call = run_tests_call();
            call.call = id;
            call.name = QUERY.to_string();
            call.input = serde_json::json!({ "sql": sql }).to_string();
            let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
            tools.call(call, CallReply::new(WORK, id, to));
            let message = said.recv().await.expect("the call is answered");
            let service::Message::Happened {
                event: engine::Event::Queried { halt, outcome, .. },
                ..
            } = message
            else {
                panic!("{sql}: the call did not hand back an answer to a query");
            };
            assert_eq!(halt, id);
            assert_eq!(
                outcome,
                work::QueryOutcome {
                    failed,
                    reads: reads.to_string()
                },
                "{sql}"
            );
        }
    }

    // The tests and the named checks the call says are red on main, the machine of the work's build it says, and the turns
    // that measurements of the call took and no end was kept for, reach the host's request to run tests, as the host
    // reads them to say a failure of the agent's request also fails on main, to place the run by the build and to take the
    // turn of a slice whose run it finds on a machine already: the route from the call the service built to the host's
    // stop. Fails where the stop is built without any of them, or with one in another's place. Well under a second
    // alone: a repository on disk and the fake host; no other test holds the call to the stop.
    #[tokio::test]
    async fn the_tests_and_checks_red_on_main_the_works_build_machine_and_the_turns_taken_that_a_call_says_reach_the_host_that_runs_the_tests()
     {
        use crate::host::fake::Told;
        use driver::red_main::{RedCheck, RedTest};
        let repo = Repo::new("true");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let tools = Tools::new(
            Fake::new("unused").runs("The tests passed."),
            repo.project.clone(),
            repo.data.clone(),
            TAG.to_string(),
            Arc::new(Mutex::new(())),
            Querying::new(Limits::FIXED, None, &repo.data, ""),
            said(),
        );
        let mut call = run_tests_call();
        let test = RedTest {
            unit: "carry".to_string(),
            name: "a_test".to_string(),
            head: "m1".to_string(),
            over_limit: None,
        };
        let check = RedCheck {
            name: "lint".to_string(),
            head: "m1".to_string(),
        };
        call.red_on_main = vec![test.clone()];
        call.red_checks_on_main = vec![check.clone()];
        call.built_on = Some("nuc".to_string());
        let turn = store::TurnTaken {
            work: WORK,
            asking: "call/2".to_string(),
            measure: "rebuild".to_string(),
            again: 0,
            slice: Some(0),
            visit: 0,
            machine: "14900k".to_string(),
            asked: work::Time(1_000),
            began: work::Time(1_500),
            cores: Some(1),
        };
        call.turns_without_end = vec![turn.clone()];
        let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
        tools.call(call, CallReply::new(WORK, HaltId(2), to));
        said.recv().await.expect("the call is answered");
        assert_eq!(
            tools.inner.host.told(),
            [Told {
                known: None,
                red_tests: vec![test],
                red_checks: vec![check],
                built_on: Some("nuc".to_string()),
                workflow_times: Default::default(),
                turns_without_end: vec![turn],
            }]
        );
    }

    // The host is told when the call began, as the work's records say it: the time of the entry that recorded the call,
    // so that it finds the runs it asked for before the engine started again, however long ago they were made. A call
    // the records do not hold has none.
    #[tokio::test]
    async fn the_host_is_given_the_time_the_works_records_say_the_call_began() {
        let repo = Repo::new("true");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let host = Fake::new("unused").runs("The tests passed.");
        let tools = Tools::new(
            host,
            repo.project.clone(),
            repo.data.clone(),
            TAG.to_string(),
            Arc::new(Mutex::new(())),
            Querying::new(Limits::FIXED, None, &repo.data, ""),
            said(),
        );
        let mut held = work::Work::default();
        let called = |call, at| decide::Halted {
            halt: HaltId(call),
            run: decide::RunId(1),
            on: None,
            at: decide::Seq(at),
        };
        held.records.extend_halted([called(1, 2), called(2, 6)]);
        held.moments = vec![
            work::Moment {
                from: decide::Seq(1),
                at: work::Time(1_000),
                launch: None,
                applied: None,
            },
            work::Moment {
                from: decide::Seq(5),
                at: work::Time(5_000),
                launch: None,
                applied: None,
            },
            work::Moment {
                from: decide::Seq(9),
                at: work::Time(9_000),
                launch: None,
                applied: None,
            },
        ]
        .into();
        let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
        let mut recorded = run_tests_call();
        recorded.kept = Arc::new(held);
        tools.call(recorded, CallReply::new(WORK, HaltId(2), to.clone()));
        said.recv().await.expect("the call is answered");
        // Another call, which the records do not hold.
        let mut unrecorded = run_tests_call();
        unrecorded.call = HaltId(3);
        tools.call(unrecorded, CallReply::new(WORK, HaltId(3), to));
        said.recv().await.expect("the call is answered");
        assert_eq!(tools.inner.host.began(), [Some(work::Time(5_000)), None]);
    }

    // A call the host could not carry out for now is not answered with the failure: it is said to be held, with why and
    // when it may be asked again. Given again once the records hold it, it is carried out again, as another call, and
    // answered.
    #[tokio::test]
    async fn a_call_the_host_could_not_carry_out_for_now_is_held_and_carried_out_again_when_given_again() {
        use decide::{Held, Obstacle, Retry};
        let repo = Repo::new("true");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let limit = Failed::held(
            "HTTP 403: API rate limit exceeded",
            Obstacle::Limit,
            Some(Retry::In(60)),
        );
        let host = Fake::new("unused").runs("The tests passed.").fails(limit);
        let tools = Tools::new(
            host,
            repo.project.clone(),
            repo.data.clone(),
            TAG.to_string(),
            Arc::new(Mutex::new(())),
            Querying::new(Limits::FIXED, None, &repo.data, ""),
            said(),
        );
        let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
        tools.call(run_tests_call(), CallReply::new(WORK, HaltId(2), to.clone()));
        let Some(service::Message::Happened { event, .. }) = came.recv().await else {
            panic!("the call is said to be held");
        };
        assert_eq!(
            event,
            engine::Event::Held {
                halt: HaltId(2),
                obstacle: Obstacle::Limit,
                retry: Some(Retry::In(60)),
            }
        );
        // The records now hold the call as held, until a wait of the engine's.
        let mut records = work::Work::default();
        let called = |call, at| decide::Halted {
            halt: HaltId(call),
            run: decide::RunId(1),
            on: None,
            at: decide::Seq(at),
        };
        records.records.extend_halted([called(2, 1), called(3, 3)]);
        records.records.extend_held([Held {
            halt: HaltId(2),
            wait: HaltId(3),
            at: decide::Seq(4),
            obstacle: Obstacle::Limit,
        }]);
        let mut again = run_tests_call();
        again.kept = Arc::new(records);
        tools.call(again, CallReply::new(WORK, HaltId(2), to));
        let carried_out = tokio::time::timeout(std::time::Duration::from_secs(10), came.recv()).await;
        let Ok(Some(service::Message::Happened { event, .. })) = carried_out else {
            panic!("the call is carried out again and answered");
        };
        let engine::Event::Done { halt: call, result } = event else {
            panic!("the call has its result: {event:?}");
        };
        assert_eq!(call, HaltId(2));
        assert!(result.contains("The tests passed."), "{result}");
        assert_eq!(
            tools.inner.host.askings(),
            [Asking::Call(HaltId(2)), Asking::Call(HaltId(2))]
        );
    }

    // The local host runs the project's check command and reads no JUnit: a call that runs it says the host gives no
    // time of any test, so that the work's records tell a host that gives none from a run that ran no test.
    #[tokio::test]
    async fn the_local_host_says_it_gives_no_time_of_any_test_for_a_call_that_runs_the_check() {
        let repo = Repo::new("true");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let place = repo.place(WORK);
        let branch = Branch {
            work: WORK,
            item: store::ItemNumber(36),
            title: "Greet the user",
            about: "",
            place: &place,
            continues: None,
            batch: false,
        };
        let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
        let reply = CallReply::new(WORK, HaltId(7), to);
        let mut stop = Stop::never().hosting(reply.hosting());
        let named = Named {
            tests: vec!["a".to_string()],
            ..Named::default()
        };
        (repo
            .local()
            .run_tests(&branch, &named, Asking::Call(HaltId(7)), &Mutex::new(()), &mut stop)
            .await)
            .expect("it runs")
            .expect("nothing stopped it");
        let commit = git::git(Git::Read, &repo.project.repo, &["rev-parse", &place.reference()])
            .await
            .unwrap();
        let mut readings = Vec::new();
        while let Ok(message) = said.try_recv() {
            if let service::Message::Happened {
                event: engine::Event::Timed { reading },
                ..
            } = message
            {
                readings.push(reading);
            }
        }
        assert_eq!(
            readings,
            [work::Reading {
                asking: "call/7".to_string(),
                source: work::Source::Command,
                commit,
                workflow: String::new(),
                again: 0,
                slice: 0,
                measure: String::new(),
                base: None,
                steps: Vec::new(),
                run: None,
                picked: None,
                jobs: Vec::new(),
                tests: Vec::new(),
                measured_slice: None,
            }]
        );
    }

    // The tools and the acts of a project are made holding one lock of its repository, so that a call of `run_tests`
    // that makes a checkout there waits where an act holds it. The test holds the acts' lock, as an act does, and a
    // call of the local host, made by the same function that makes the installation's tools, says what it runs on and
    // then waits: it is not answered, and makes no checkout, until it waits for the lock, and is answered once the lock is
    // let go. Given a lock of its own, it would be answered and never wait for this one.
    #[tokio::test]
    async fn a_call_of_the_local_host_waits_for_the_lock_the_acts_of_its_project_hold() {
        use std::time::Duration;
        let repo = Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let (acts, tools, _watch, _main) = crate::parts(
            repo.local(),
            &repo.project,
            &repo.data,
            TAG,
            (
                crate::acts::words(),
                service::Swap::new(crate::acts::Protecting::default()),
                None,
            ),
            (
                Querying::new(Limits::FIXED, None, &repo.data, ""),
                said(),
                service::Swap::new(Locking::none()),
            ),
            std::sync::Arc::new(service::SystemClock),
        );
        let lock = acts.repository();
        let held = lock.lock().await;
        let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
        tools.call(run_tests_call(), CallReply::new(WORK, HaltId(2), to));
        // The call says what it runs on just before it asks for the lock.
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                match came.recv().await.expect("the call goes on") {
                    service::Message::Happened {
                        event: engine::Event::Timed { .. },
                        ..
                    } => break,
                    service::Message::Happened {
                        event: engine::Event::Done { result, .. },
                        ..
                    } => panic!("the call was answered while the acts held the lock: {result}"),
                    _ => {}
                }
            }
        })
        .await
        .expect("the call says what it runs on");
        crate::git::tests::held_until_waited_for(&lock, held, || {
            while let Ok(message) = came.try_recv() {
                if let service::Message::Happened {
                    event: engine::Event::Done { result, .. },
                    ..
                } = message
                {
                    panic!("the call was answered while the acts held the lock: {result}");
                }
            }
            assert!(
                !git::checking_of(&started.place, "call-2").exists(),
                "the call made its checkout while the acts held the lock"
            );
        })
        .await;
        let result = tokio::time::timeout(Duration::from_secs(10), result_of(&mut came))
            .await
            .expect("the call is answered once the lock is let go");
        assert!(result.contains("passed"), "{result}");
    }

    /// The result of the call that the messages given back bring, the first.
    async fn result_of(came: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>) -> String {
        loop {
            if let service::Message::Happened {
                event: engine::Event::Done { result, .. },
                ..
            } = came.recv().await.expect("the call goes on")
            {
                return result;
            }
        }
    }

    // A call of a tool that is withdrawn with nothing of it running has the result of a call withdrawn, in the words
    // the tools were given.
    #[tokio::test]
    async fn a_tool_call_withdrawn_has_the_result_the_words_given_the_tools_say() {
        let repo = Repo::new("true");
        let tools = Tools::new(
            Fake::new("unused"),
            repo.project.clone(),
            repo.data.clone(),
            TAG.to_string(),
            Arc::new(Mutex::new(())),
            Querying::new(Limits::FIXED, None, &repo.data, ""),
            said(),
        );
        let call = run_tests_call();
        let (to, mut down) = tokio::sync::mpsc::unbounded_channel();
        tools.withdraw(call, CallReply::new(WORK, HaltId(2), to));
        let Some(service::Message::Happened {
            event: engine::Event::Done { result, .. },
            ..
        }) = down.recv().await
        else {
            panic!("the call has its result");
        };
        assert_eq!(result, said().withdrawn);
    }

    #[test]
    fn a_request_names_tests_checks_and_a_commit_each_once_or_nothing() {
        let input = r#"{"tests": ["tools::tests::a", "  src/x.test.ts > a describe > its title ", "tools::tests::a", " "],
                        "checks": ["lint"], "commit": " HEAD~1 "}"#;
        assert_eq!(
            asked(input).expect("read"),
            Named {
                tests: vec![
                    "tools::tests::a".to_string(),
                    "src/x.test.ts > a describe > its title".to_string()
                ],
                checks: vec!["lint".to_string()],
                commit: Some("HEAD~1".to_string()),
                ..Named::default()
            }
        );
        for whole in ["", "  ", "{}", r#"{"tests": [], "checks": [], "commit": " "}"#] {
            assert_eq!(asked(whole).unwrap(), Named::default(), "{whole:?}");
        }
        for wrong in [
            r#"{"test": ["a"]}"#,
            r#"{"tests": "a"}"#,
            r#"{"commit": ["a"]}"#,
            "tools::tests::a",
        ] {
            assert!(asked(wrong).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn a_test_name_can_hold_a_backslash_but_cannot_span_lines() {
        let literal = r"a describe > first\nsecond";
        let input = serde_json::json!({"tests": [literal]}).to_string();
        assert_eq!(asked(&input).expect("read").tests, [literal]);

        // A line break inside a name would split it. One at an end must be caught before trimming.
        let inside = [
            "\n", "\r\n", "\r", "\x0b", "\x0c", "\x1c", "\x1d", "\x1e", "\u{85}", "\u{2028}", "\u{2029}",
        ]
        .map(|line_break| format!("a describe > first{line_break}second"));
        for name in [format!("\n{literal}"), format!("{literal}\n")]
            .into_iter()
            .chain(inside)
        {
            let input = serde_json::json!({"tests": [name]}).to_string();
            let why = asked(&input).expect_err("the request names one test across two lines");
            assert!(
                why.contains("line break") && why.contains(&format!("{name:?}")),
                "{why}"
            );
        }

        let first = "first\ncase";
        let second = "second\rcase";
        let input = serde_json::json!({"tests": [first, literal, second]}).to_string();
        let why = asked(&input).expect_err("the request names two tests across lines");
        for name in [first, second] {
            assert!(why.contains(&format!("{name:?}")), "{why}");
        }
        assert!(!why.contains(&format!("{literal:?}")), "{why}");
    }

    // `publish`, with which an agent once asked for a commit to be left on GitHub for a workflow it started itself, is no
    // field of a request: the agent has no way to start one, and a request that names it is not read, in either form
    // it was read in. Well under a millisecond alone; no other test reads this field.
    #[test]
    fn a_request_that_names_publish_is_not_read() {
        for wrong in [
            r#"{"publish": true}"#,
            r#"{"publish": false}"#,
            r#"{"tests": ["a"], "publish": true, "commit": "HEAD~1"}"#,
        ] {
            let why = asked(wrong).expect_err(wrong);
            assert!(why.contains("unknown field `publish`"), "{wrong}: {why}");
        }
    }

    // The workflows a request names are file names of the commit, each taken once and in the order named, and a request
    // that names only workflows asks for something to be run; a name with a path in it, with `..`, with a character a
    // shell would treat specially, or with no `.yml` or `.yaml` ending is refused, saying which, and nothing is named
    // then. Well under a millisecond alone; no other test holds what a workflow's name may hold.
    #[test]
    fn a_request_names_workflow_files_and_nothing_that_is_more_than_a_file_name() {
        let named = asked(r#"{"workflows": [" tmp-a.yml ", "tmp-b.yaml", "tmp-a.yml"]}"#).expect("read");
        assert_eq!(named.workflows, ["tmp-a.yml", "tmp-b.yaml"]);
        assert!(!named.is_empty());
        for wrong in [
            r#"{"workflows": ["../x.yml"]}"#,
            r#"{"workflows": [".github/workflows/x.yml"]}"#,
            r#"{"workflows": ["x..y.yml"]}"#,
            r#"{"workflows": [".hidden.yml"]}"#,
            r#"{"workflows": ["x.yml; ls"]}"#,
            r#"{"workflows": ["x.txt"]}"#,
            r#"{"workflows": [".yml"]}"#,
            r#"{"workflows": "x.yml"}"#,
        ] {
            assert!(asked(wrong).is_err(), "{wrong}");
        }
    }

    // The measurements a request names are names, in the order named, with the inputs each sets and the resolution of
    // each metric it sets, and both are data: a name that holds a character a shell would treat specially, or white
    // space inside it, is refused saying which, and so is an input's value with such a character, though a value may
    // hold spaces; nothing is named then. A resolution is a number, which the host judges against the measurement's
    // metrics. A measurement named twice runs twice, as with other inputs it measures something else. Well under a
    // millisecond alone; no other test holds what a measurement's name, its inputs and its resolution may hold.
    #[test]
    fn a_request_names_measurements_with_their_inputs_and_none_that_a_shell_would_read_as_more_than_data() {
        let input = r#"{"measure": [{"name": " compare ", "inputs": {"tests": "set get", "cpus": "0-15,16"},
            "resolution": {" rps ": 0.01}}, {"name": "compare"}]}"#;
        let named = asked(input).expect("read");
        let set = BTreeMap::from([
            ("cpus".to_string(), "0-15,16".to_string()),
            ("tests".to_string(), "set get".to_string()),
        ]);
        assert_eq!(
            named.measure,
            [
                Measure {
                    name: "compare".to_string(),
                    inputs: set,
                    resolution: BTreeMap::from([("rps".to_string(), flow::agents::Resolution(0.01))]),
                },
                Measure {
                    name: "compare".to_string(),
                    inputs: BTreeMap::new(),
                    resolution: BTreeMap::new(),
                },
            ]
        );
        assert!(asked(r#"{"measure": [{"name": "m", "resolution": {"rps": "fine"}}]}"#).is_err());
        assert!(named.tests.is_empty() && named.checks.is_empty() && !named.is_empty());
        for wrong in [
            "a b", "a;b", "$HOME", "a`b`", "a\"b", "a'b", "a|b", "a&b", "a>b", "(a)", "a*", "a/b", "",
        ] {
            let input = serde_json::json!({ "measure": [{ "name": wrong }] }).to_string();
            let said = asked(&input).expect_err(wrong);
            assert!(said.contains(&format!("{wrong:?}")), "{wrong}: {said}");
            let input = serde_json::json!({ "measure": [{ "name": "m", "inputs": { wrong: "1" } }] }).to_string();
            let said = asked(&input).expect_err(wrong);
            assert!(said.contains(&format!("{wrong:?}")), "{wrong}: {said}");
        }
        for wrong in [
            "a;b", "$HOME", "a`b`", "a\"b", "a'b", "a|b", "a&b", "a>b", "(a)", "a*", "{commit}", "a\nb",
        ] {
            let input = serde_json::json!({ "measure": [{ "name": "m", "inputs": { "tests": wrong } }] }).to_string();
            let said = asked(&input).expect_err(wrong);
            assert!(said.contains(&format!("{wrong:?}")), "{wrong}: {said}");
        }
        // A list of bare names is the form of an earlier engine, and no request now.
        assert!(asked(r#"{"measure": ["a_measurement"]}"#).is_err());
    }

    #[tokio::test]
    async fn a_request_that_cannot_be_read_is_sent_back_in_the_words_of_the_flow_and_runs_nothing() {
        let repo = Repo::new("true");
        let host = Fake::new("main").runs("ran");
        let said = answered_on(&host, &repo, RUN_TESTS, r#"{"test": ["a"]}"#).await;
        assert!(
            said.starts_with("The request cannot be read: unknown field `test`"),
            "{said}"
        );
        assert!(host.asked().is_empty(), "{:?}", host.asked());
    }

    #[tokio::test]
    async fn the_host_is_asked_for_what_the_request_names_and_what_it_says_is_the_result() {
        let repo = Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        crate::git::tests::commit(&started.place.dir, "greeting.txt", "Hello, you.\n");
        let host = Fake::new("main").runs("ran what was named");
        let input = r#"{"tests": ["a"], "checks": ["lint"]}"#;
        assert_eq!(answered_on(&host, &repo, RUN_TESTS, input).await, "ran what was named");
        assert_eq!(answered_on(&host, &repo, RUN_TESTS, "{}").await, "ran what was named");
        let named = Named {
            tests: vec!["a".to_string()],
            checks: vec!["lint".to_string()],
            ..Named::default()
        };
        assert_eq!(
            host.asked(),
            [Asked::RunTests(named), Asked::RunTests(Named::default())]
        );
    }

    #[tokio::test]
    async fn tests_whose_project_runs_whole_say_the_names_are_not_run_apart() {
        let repo = Repo::new("echo all is well");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let said = answered_with(&repo, RUN_TESTS, r#"{"tests": ["tools::tests::a"]}"#, &[]).await;
        assert!(
            said.starts_with(
                "The tests and checks you named are not run separately: the whole command runs.\n\nThe check `echo \
                 all is well` passed."
            ),
            "{said}"
        );
    }

    // The local host runs the command on a checkout of the commit named, as it would be merged, so a file that is in no
    // commit is not in what the command sees, and a commit that is not the branch's last is run as it is. The command
    // lists the files of its directory.
    #[tokio::test]
    async fn a_commit_named_where_the_check_runs_on_a_checkout_is_the_commit_that_runs_and_what_is_not_in_it_is_not_seen()
     {
        let repo = Repo::new("ls");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let first = crate::git::tests::commit(&started.place.dir, "first.txt", "one\n");
        crate::git::tests::commit(&started.place.dir, "second.txt", "two\n");
        std::fs::write(started.place.dir.join("left.txt"), "not committed\n").unwrap();
        let input = serde_json::json!({ "tests": ["a"], "commit": first }).to_string();
        let said = answered_with(&repo, RUN_TESTS, &input, &[]).await;
        assert!(said.contains("first.txt"), "{said}");
        assert!(!said.contains("second.txt") && !said.contains("left.txt"), "{said}");
        assert!(
            !git::checking_of(&started.place, "call-1").exists(),
            "the checkout is taken away"
        );
    }

    // Where the check is the project's command, it runs the tests alone: a measurement named is refused and nothing is
    // run, and the local words, which say what the tool does there, name no measurement. Milliseconds alone, as the
    // test beside it; the one test of the local host's refusal of a measurement.
    #[tokio::test]
    async fn a_measurement_named_where_the_check_runs_the_tests_alone_is_refused_and_the_command_is_not_run() {
        let repo = Repo::new("echo all is well");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let said = answered_with(
            &repo,
            RUN_TESTS,
            r#"{"tests": ["a"], "measure": [{"name": "scripts"}]}"#,
            &[],
        )
        .await;
        assert_eq!(
            said,
            "Nothing was run: the check runs the project's tests alone, so no measurement can be named."
        );
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../flow/agents/tools/run_tests.toml"
        ));
        let tool: flow::agents::Tool = toml::from_str(text).expect("the file of run_tests reads");
        assert!(!tool.words_local.expect("words for the local host").contains("measure"));
    }

    // Where the check is the project's command, nothing is pushed to start a workflow: a workflow named is refused and
    // the command is not run, and the local words, which say what the tool does there, name no workflow. Milliseconds
    // alone; the one test of the local host's refusal of a workflow, and of a job's log, which it has none of either.
    #[tokio::test]
    async fn a_workflow_named_where_the_check_runs_the_tests_alone_is_refused_and_the_command_is_not_run() {
        let repo = Repo::new("echo all is well");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let said = answered_locking(
            &repo.local(),
            &repo,
            RUN_TESTS,
            r#"{"tests": ["a"], "workflows": ["tmp-install.yml"], "lock": true}"#,
            &two_lock_files(),
            true,
        )
        .await;
        assert_eq!(
            said,
            "Nothing was run: the check runs the project's tests alone, with no push to start a workflow, so no \
             workflow can be named."
        );
        assert!(!repo.place(WORK).dir.join("a.lock").exists());
        let said = answered_with(&repo, RUN_TESTS, r#"{"log": ["test"]}"#, &[]).await;
        assert_eq!(
            said,
            "Nothing was run: the check runs the project's tests alone, with no jobs on a host, so no job's log can be \
             given."
        );
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../flow/agents/tools/run_tests.toml"
        ));
        let tool: flow::agents::Tool = toml::from_str(text).expect("the file of run_tests reads");
        assert!(!tool.words_local.expect("words for the local host").contains("workflow"));
        // What a refused start of a workflow and a lock request during a merge say to do, in the words as they are given.
        let run = tool.run.expect("words of a run");
        assert!(
            run.dispatch_refused
                .contains("engine and the workflow on {main} do not match")
        );
        let lock = tool.lock.expect("words of the lock step");
        assert!(lock.merging.contains("git checkout MERGE_HEAD -- <file>"));
    }

    #[tokio::test]
    async fn tests_that_could_not_be_run_say_why_once_and_are_not_tried_again() {
        let repo = Repo::new("true");
        let host = Fake::new("main");
        let said = answered_on(&host, &repo, RUN_TESTS, "").await;
        let why = crate::host::fake::NO_TOOLS;
        assert_eq!(said, format!("No check ran ({why})."));
        assert_eq!(host.asked(), [Asked::RunTests(Named::default())]);
    }

    // A request asks for the lock files with a boolean alone: it names nothing to run, and a word in its place is no
    // request.
    #[test]
    fn a_request_for_the_lock_files_is_a_boolean_and_asks_nothing_else_of_the_host() {
        let named = asked(r#"{"lock": true}"#).expect("read");
        assert!(named.lock && named.is_empty() && named.asks_only_lock(), "{named:?}");
        let with_tests = asked(r#"{"lock": true, "tests": ["a"]}"#).expect("read");
        assert!(with_tests.lock && !with_tests.asks_only_lock(), "{with_tests:?}");
        assert!(!asked(r#"{"lock": false}"#).expect("read").lock);
        assert!(asked(r#"{"lock": "yes"}"#).is_err());
    }

    /// The commands of a project that keeps two lock files, each written by a command of its own.
    pub(crate) fn two_lock_files() -> Locking {
        let entry = |command: &str, file: &str| flow::agents::Lock {
            command: command.to_string(),
            files: vec![file.to_string()],
        };
        Locking {
            entries: vec![
                entry("echo one > a.lock", "a.lock"),
                entry("echo two > b.lock", "b.lock"),
            ],
            ..Locking::none()
        }
    }

    // A request for the lock files and the tests: the lock files are made and committed first, so that the host runs the
    // tests on the commit that holds them. Here the host is the local repository, whose check reads the worktree.
    #[tokio::test]
    async fn the_tests_named_with_the_lock_files_run_after_them_on_the_commit_that_holds_them() {
        let repo = Repo::new("git rev-parse HEAD && cat a.lock b.lock");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let host = repo.local();
        let said = answered_locking(
            &host,
            &repo,
            RUN_TESTS,
            r#"{"lock": true, "checks": ["x"]}"#,
            &two_lock_files(),
            true,
        )
        .await;
        let head = git::git(Git::Read, &repo.place(WORK).dir, &["rev-parse", "HEAD"])
            .await
            .unwrap();
        let (standing, tests) = said
            .split_once("\n\n")
            .expect("the lock text, a blank line, the tests' result");
        assert_eq!(standing, format!("LOCK-STANDING {head}"));
        assert!(tests.contains("passed") && tests.contains("one\ntwo"), "{tests}");
        assert!(tests.contains(&head), "{tests}");
    }

    // Pause at the host boundary by keeping the exact request the tool hands it. The local host takes that
    // request after another writer commits. The check prints the id it actually ran on, even if both commits
    // have the same lock files.
    #[tokio::test]
    async fn a_commit_between_the_lock_step_and_the_test_run_does_not_change_what_the_host_tests() {
        let repo = Repo::new("git rev-parse HEAD");
        let place = repo.place(WORK);
        git::start(&repo.project, &place, "main", "main", ()).await.unwrap();
        let host = Fake::new("main").runs("The tests passed.");
        let said = answered_locking(
            &host,
            &repo,
            RUN_TESTS,
            r#"{"lock": true, "checks": ["x"]}"#,
            &two_lock_files(),
            true,
        )
        .await;
        let locked = git::tests::run(&place.dir, &["rev-parse", "HEAD"]);
        assert!(said.starts_with(&format!("LOCK-STANDING {locked}\n\n")), "{said}");
        let sent = host.asked();
        let [Asked::RunTests(named)] = sent.as_slice() else {
            panic!("the request to the host: {sent:?}");
        };
        let later = git::tests::commit(&place.dir, "another.txt", "After the lock step.\n");
        assert_ne!(later, locked);
        let branch = Branch {
            work: WORK,
            item: store::ItemNumber(36),
            title: "Greet the user",
            about: "",
            place: &place,
            continues: None,
            batch: false,
        };
        let result = repo
            .local()
            .run_tests(
                &branch,
                named,
                Asking::Call(HaltId(1)),
                &Mutex::new(()),
                &mut Stop::never(),
            )
            .await
            .expect("the local command runs")
            .expect("nothing stopped it");
        assert!(
            result.contains(&locked),
            "the lock step reported {locked}, the branch moved to {later}, the check said {result}"
        );
    }

    // On the other host the lock step is the same and asks the host nothing where nothing else is named; with tests it
    // asks the host once, after the lock files.
    #[tokio::test]
    async fn the_lock_step_is_the_same_on_a_host_that_runs_the_tests_elsewhere_and_asks_it_only_for_what_else_is_named()
    {
        let repo = Repo::new("true");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let host = Fake::new("main").runs("The tests passed.");
        let alone = answered_locking(&host, &repo, RUN_TESTS, r#"{"lock": true}"#, &two_lock_files(), true).await;
        assert!(alone.starts_with("LOCK-STANDING "), "{alone}");
        assert!(
            host.asked().is_empty(),
            "nothing was asked of the host: {:?}",
            host.asked()
        );
        let with = answered_locking(
            &host,
            &repo,
            RUN_TESTS,
            r#"{"lock": true, "tests": ["a"]}"#,
            &two_lock_files(),
            true,
        )
        .await;
        assert!(
            with.starts_with("LOCK-STANDING ") && with.ends_with("\n\nThe tests passed."),
            "{with}"
        );
        assert_eq!(host.asked().len(), 1);
    }

    // A request whose lock commands fail asks the host for nothing else, and says the failure.
    #[tokio::test]
    async fn a_request_whose_lock_command_fails_runs_no_test() {
        let repo = Repo::new("true");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let host = Fake::new("main").runs("The tests passed.");
        let failing = Locking {
            entries: vec![flow::agents::Lock {
                command: "exit 4".to_string(),
                files: vec!["a.lock".to_string()],
            }],
            ..Locking::none()
        };
        let said = answered_locking(
            &host,
            &repo,
            RUN_TESTS,
            r#"{"lock": true, "tests": ["a"]}"#,
            &failing,
            true,
        )
        .await;
        assert!(said.starts_with("LOCK-FAILED exit 4 (exit status: 4)"), "{said}");
        assert!(host.asked().is_empty());
    }

    // A cell that only reads, or only changes tests, is refused the lock files whatever the request names, before any
    // command runs.
    #[tokio::test]
    async fn a_request_from_a_cell_that_may_not_change_the_branch_is_refused_and_runs_nothing() {
        let repo = Repo::new("true");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let host = Fake::new("main").runs("The tests passed.");
        let said = answered_locking(
            &host,
            &repo,
            RUN_TESTS,
            r#"{"lock": true, "tests": ["a"]}"#,
            &two_lock_files(),
            false,
        )
        .await;
        assert_eq!(said, "LOCK-NOT-ITS-TO-CHANGE");
        assert!(host.asked().is_empty());
        assert!(!repo.place(WORK).dir.join("a.lock").exists());
    }

    // The cell that makes a call is found from the run the call is made in, in the work's records and in the flow: a cell
    // whose agents only read, or only change the tests, may not change the branch, nor may a call whose run is unknown.
    #[test]
    fn the_cell_of_a_call_may_change_the_branch_unless_its_agents_only_read_or_only_change_tests() {
        let mut call = run_tests_call();
        call.run = decide::RunId(2);
        let id = call.flow.cells[0].id.clone();
        let mut work = work::Work::default();
        work.records.push_started(decide::records::Started {
            run: decide::RunId(1),
            cell: id.clone(),
            at: decide::Seq(1),
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        call.kept = Arc::new(work);
        assert!(!may_change(&call), "the call's run is not the one started");
        call.run = decide::RunId(1);
        assert!(may_change(&call));
        for (reads, tests) in [(true, false), (false, true)] {
            let mut flow = (*call.flow).clone();
            flow.cells[0].reads_only = reads;
            flow.cells[0].tests_only = tests;
            call.flow = Arc::new(flow);
            assert!(!may_change(&call), "reads_only {reads}, tests_only {tests}");
        }
    }

    pub(crate) fn check_message_lock(flow: &flow::Compiled, cell: &flow::CellSpec, expected: bool) {
        let mut call = run_tests_call();
        call.input = r#"{"lock":true}"#.to_string();
        let mut work = work::Work::default();
        work.records.push_started(decide::records::Started {
            run: call.run,
            cell: cell.id.clone(),
            at: decide::Seq(1),
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        call.flow = Arc::new(flow.clone());
        call.kept = Arc::new(work);
        assert_eq!(may_change(&call), expected, "{}", cell.id);
    }

    /// A call of `run_tests` with this input, made by the run of a cell the work's records say it started, a cell
    /// whose agents only read where `reads_only`, only change the project's tests where `tests_only`, and else may
    /// change the work's branch.
    pub(crate) fn lock_call(input: &str, reads_only: bool, tests_only: bool) -> ToolCall {
        let mut call = run_tests_call();
        call.input = input.to_string();
        let mut flow = (*call.flow).clone();
        flow.cells[0].reads_only = reads_only;
        flow.cells[0].tests_only = tests_only;
        let mut work = work::Work::default();
        work.records.push_started(decide::records::Started {
            run: call.run,
            cell: flow.cells[0].id.clone(),
            at: decide::Seq(1),
            because: Vec::new(),
            basis: BTreeMap::new(),
        });
        call.flow = Arc::new(flow);
        call.kept = Arc::new(work);
        call
    }

    // Asked through the tools, as the loop asks, a request for the lock files is the cell's whose run made the call: a
    // cell whose agents only read, or only change the tests, is refused it and nothing runs, and one that may change
    // the branch has the lock files made. The tools read the cell from the work's records and the flow themselves.
    #[tokio::test]
    async fn a_request_for_the_lock_files_is_refused_through_the_tools_to_a_cell_that_may_not_change_the_branch() {
        let repo = Repo::new("true");
        git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        let writing = flow::agents::Lock {
            command: "echo one > a.lock".to_string(),
            files: vec!["a.lock".to_string()],
        };
        let tools = Tools::new(
            Fake::new("main").runs("The tests passed."),
            repo.project.clone(),
            repo.data.clone(),
            TAG.to_string(),
            Arc::new(Mutex::new(())),
            Querying::new(Limits::FIXED, None, &repo.data, ""),
            said(),
        )
        .declared_by(service::Swap::new(Locking {
            entries: vec![writing],
            ..Locking::none()
        }));
        let file = repo.place(WORK).dir.join("a.lock");
        let cells = [(true, false, false), (false, true, false), (false, false, true)];
        for (n, (reads_only, tests_only, may_change)) in cells.into_iter().enumerate() {
            // Each is a call of its own: the tools take a call they were given again for the one they have answered.
            let id = HaltId(2 + n as u64);
            let (to, mut came) = tokio::sync::mpsc::unbounded_channel();
            let mut call = lock_call(r#"{"lock": true}"#, reads_only, tests_only);
            call.call = id;
            tools.call(call, CallReply::new(WORK, id, to));
            let Some(service::Message::Happened {
                event: engine::Event::Done { result, .. },
                ..
            }) = came.recv().await
            else {
                panic!("the call is answered");
            };
            let what = format!("reads_only {reads_only}, tests_only {tests_only}");
            match may_change {
                false => assert_eq!(result, "LOCK-NOT-ITS-TO-CHANGE", "{what}"),
                true => assert!(result.starts_with("LOCK-STANDING "), "{what}: {result}"),
            }
            assert_eq!(file.exists(), may_change, "{what}: the command ran only where it may");
        }
    }
}
