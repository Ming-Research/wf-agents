//! Lookup of formal workflow dispatches derived from the hosted operation journal.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound::{Excluded, Included};
use std::sync::Arc;

use decide::{RunId, Seq, count_read};

use crate::keyed::Keyed;
use crate::{CheckCi, CheckCiDispatch, CheckCiOperation, CheckCiPlace, Source};

/// The evidence common to requests with comparable effective inputs.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RequestKey {
    pub candidate: String,
    pub repository: String,
    pub workflow: String,
    pub runner: String,
    pub reference: String,
    pub source: String,
    pub first: bool,
    pub again: u32,
    pub inputs: String,
}

impl RequestKey {
    fn of(workflow: &str, candidate: &str, runner: &str, evidence: &CheckCiDispatch) -> Option<Self> {
        let request = evidence.request.as_ref()?;
        if !matches!(request.role, Source::First | Source::Full) {
            return None;
        }
        Some(Self {
            candidate: candidate.into(),
            repository: evidence.repository.to_ascii_lowercase(),
            workflow: workflow.into(),
            runner: runner.into(),
            reference: evidence.reference.clone(),
            source: request.source.clone(),
            first: request.role == Source::First,
            again: request.again,
            inputs: request
                .inputs_without_call
                .as_ref()
                .filter(|inputs| inputs.starts_with("sha256:workflow-inputs:v2:"))
                // default: an older digest is compared using the exact wire inputs, in its own lookup range.
                .map_or_else(String::new, String::clone),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Run {
    basis: Option<Seq>,
    handoff: Option<Seq>,
    predecessor: Option<RunId>,
    offered: BTreeMap<(String, String), Call>,
    retired: BTreeSet<(String, String)>,
    retirement_counts: BTreeMap<(String, String), usize>,
    known_ids: BTreeMap<(String, String), Vec<u64>>,
    ids: BTreeMap<u64, (String, String)>,
    without_limit: BTreeMap<(String, String), Seq>,
    calls: BTreeMap<(String, String), Call>,
    exact: BTreeMap<(RequestKey, bool, Seq), (String, String)>,
    exact_calls: BTreeMap<Seq, (String, String)>,
    cleanup: [BTreeSet<Seq>; 2],
    startup: Vec<Seq>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Call {
    origin: CheckCiPlace,
    exact: Option<RequestKey>,
    updates: Vec<CheckCiPlace>,
    ids: Vec<u64>,
    excluded: Vec<u64>,
    confirmed: bool,
    logical_call: Option<String>,
    run_id: Option<u64>,
    attempt: u64,
    ended: BTreeSet<u64>,
    listed: bool,
}

impl Call {
    fn update_cleanup(&self, cleanup: &mut [BTreeSet<Seq>; 2]) {
        self.remove_cleanup(cleanup);
        if !self.ended.contains(&self.attempt) {
            cleanup[usize::from(!self.listed)].insert(self.origin.at);
        }
    }

    fn remove_cleanup(&self, cleanup: &mut [BTreeSet<Seq>; 2]) {
        for page in cleanup {
            page.remove(&self.origin.at);
        }
    }
}

/// Derived positions in the journal. A Work snapshot shares the index until an entry is added to it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckRecovery {
    runs: Arc<BTreeMap<RunId, Arc<Run>>>,
}

impl CheckRecovery {
    pub(crate) fn keep(&mut self, entry: &CheckCi, journal: &Keyed<(RunId, Seq), CheckCi>) {
        self.keep_as(entry, entry.run, journal);
    }

    fn keep_as(&mut self, entry: &CheckCi, owner: RunId, journal: &Keyed<(RunId, Seq), CheckCi>) {
        use CheckCiOperation::*;
        let place = CheckCiPlace {
            run: entry.run,
            at: entry.at,
        };
        let inherited = if let Claim { workflow, call } = &entry.operation {
            let name = (workflow.clone(), call.clone());
            self.runs
                .get(&owner)
                .and_then(|run| {
                    run.offered
                        .get(&name)
                        .or_else(|| self.runs.get(&run.predecessor?)?.calls.get(&name))
                })
                .filter(|binding| binding.exact.is_some())
                .cloned()
        } else {
            None
        };
        let run = Arc::make_mut(Arc::make_mut(&mut self.runs).entry(owner).or_default());
        match &entry.operation {
            Basis(_) => run.basis = Some(entry.at),
            Adopt { operations, .. } => {
                run.handoff = Some(entry.at);
                let mut offered = CheckRecovery::default();
                for &place in operations {
                    if let Some(previous) = journal.get(&(place.run, place.at))
                        && !matches!(previous.operation, Adopt { .. } | Handoff { .. })
                    {
                        offered.keep_as(previous, owner, journal);
                    }
                }
                if let Some(loaded) = offered.runs.get(&owner) {
                    run.offered.clone_from(&loaded.calls);
                }
            }
            Handoff { predecessor, .. } => {
                run.handoff = Some(entry.at);
                run.predecessor = Some(*predecessor);
            }
            Claim { workflow, call } if inherited.is_some() => {
                if let Some(binding) = inherited
                    && let Some(key) = &binding.exact
                {
                    let name = (workflow.clone(), call.clone());
                    run.exact
                        .insert((key.clone(), binding.confirmed, binding.origin.at), name.clone());
                    run.exact_calls.insert(binding.origin.at, name.clone());
                    binding.update_cleanup(&mut run.cleanup);
                    for id in &binding.ids {
                        run.ids.insert(*id, name.clone());
                    }
                    run.offered.remove(&name);
                    run.calls.insert(name, binding);
                }
            }
            Dispatch {
                workflow,
                call,
                commit,
                evidence,
                prefix_completion,
                discovery_ms,
                runner,
                ..
            } => {
                let binding = (workflow.clone(), call.clone());
                if discovery_ms.is_none() {
                    run.without_limit.insert(binding.clone(), entry.at);
                } else {
                    run.without_limit.remove(&binding);
                }
                let exact = if prefix_completion.is_none() {
                    commit
                        .as_deref()
                        .zip(evidence.as_ref())
                        .zip(runner.as_deref())
                        .and_then(|((commit, evidence), runner)| RequestKey::of(workflow, commit, runner, evidence))
                } else {
                    None
                };
                if let Some(key) = &exact {
                    run.exact.insert((key.clone(), false, entry.at), binding.clone());
                    run.exact_calls.insert(entry.at, binding.clone());
                    run.cleanup[1].insert(entry.at);
                } else {
                    run.startup.push(entry.at);
                }
                let mut saved = Call {
                    origin: place,
                    exact,
                    updates: Vec::new(),
                    ids: Vec::new(),
                    excluded: Vec::new(),
                    confirmed: false,
                    run_id: None,
                    attempt: 1,
                    ended: BTreeSet::new(),
                    listed: false,
                    logical_call: evidence
                        .as_ref()
                        .and_then(|evidence| evidence.request.as_ref())
                        .map(|request| request.call.clone()),
                };
                if let Some(previous) = run.calls.remove(&binding) {
                    previous.remove_cleanup(&mut run.cleanup);
                    if let Some(key) = previous.exact {
                        run.exact.remove(&(key, previous.confirmed, previous.origin.at));
                        run.exact_calls.remove(&previous.origin.at);
                    }
                    saved.excluded = previous.excluded;
                    saved.excluded.extend(previous.ids);
                }
                if let Some(known) = run.known_ids.remove(&binding) {
                    saved.excluded.extend(known);
                }
                run.calls.insert(binding, saved);
            }
            DispatchReceipt {
                workflow,
                call,
                run: confirmed,
            }
            | Listed {
                workflow,
                call,
                confirmed: Some(confirmed),
                ..
            } => {
                let name = (workflow.clone(), call.clone());
                run.without_limit.remove(&name);
                if let Some(binding) = run.calls.get_mut(&name)
                    && let Some(key) = &binding.exact
                {
                    if !binding.confirmed {
                        run.exact.remove(&(key.clone(), false, binding.origin.at));
                        run.exact.insert((key.clone(), true, binding.origin.at), name.clone());
                        binding.confirmed = true;
                    }
                    binding.updates.push(place);
                    if binding.run_id != Some(confirmed.id) {
                        binding.run_id = Some(confirmed.id);
                        binding.ended.clear();
                        binding.attempt = 1;
                    }
                    binding.listed = true;
                    binding.update_cleanup(&mut run.cleanup);
                    if !binding.ids.contains(&confirmed.id) {
                        binding.ids.push(confirmed.id);
                    }
                    if let Listed { ids, .. } = &entry.operation {
                        binding.ids.extend(ids);
                    }
                    run.ids.insert(confirmed.id, name);
                } else {
                    run.startup.push(entry.at);
                }
            }
            Listed {
                workflow, call, ids, ..
            } => {
                let name = (workflow.clone(), call.clone());
                run.without_limit.remove(&name);
                if let Some(binding) = run.calls.get_mut(&name)
                    && binding.exact.is_some()
                {
                    binding.updates.push(place);
                    binding.ids.extend(ids);
                    binding.listed = true;
                    binding.update_cleanup(&mut run.cleanup);
                } else {
                    run.startup.push(entry.at);
                }
            }
            Rerun { id, .. }
            | RerunAccepted { id, .. }
            | RerunRefused { id, .. }
            | Cancel { id, .. }
            | CancelReply { id, .. }
            | Ended { id, .. } => {
                if let Some(name) = run.ids.get(id)
                    && let Some(binding) = run.calls.get_mut(name)
                    && binding.exact.is_some()
                {
                    binding.updates.push(place);
                    if binding.run_id == Some(*id) {
                        match entry.operation {
                            Ended { attempt, .. } => {
                                binding.ended.insert(attempt);
                            }
                            Rerun { attempt, .. } | RerunAccepted { attempt, .. } => {
                                binding.attempt = attempt;
                            }
                            RerunRefused { attempt, .. } if binding.attempt == attempt => {
                                binding.attempt = 1;
                            }
                            _ => {}
                        }
                        binding.update_cleanup(&mut run.cleanup);
                    }
                } else {
                    run.startup.push(entry.at);
                }
            }
            Retire { workflow, call } | DispatchRefused { workflow, call } => {
                let name = (workflow.clone(), call.clone());
                run.without_limit.remove(&name);
                run.offered.remove(&name);
                let retired = matches!(entry.operation, Retire { .. });
                let first_retirement = retired && run.retired.insert(name.clone());
                if let Some(binding) = run.calls.remove(&name) {
                    if first_retirement
                        && binding.origin.run == owner
                        && let Some(logical) = &binding.logical_call
                    {
                        *run.retirement_counts
                            .entry((workflow.clone(), logical.clone()))
                            .or_default() += 1;
                    }
                    binding.remove_cleanup(&mut run.cleanup);
                    if let Some(key) = binding.exact {
                        run.exact.remove(&(key, binding.confirmed, binding.origin.at));
                        run.exact_calls.remove(&binding.origin.at);
                        let known = run.known_ids.entry(name).or_default();
                        known.extend_from_slice(&binding.excluded);
                        known.extend_from_slice(&binding.ids);
                    } else if !retired {
                        run.startup.push(entry.at);
                    }
                } else if !retired {
                    run.startup.push(entry.at);
                }
            }
            _ => run.startup.push(entry.at),
        }
    }

    fn run(&self, run: RunId) -> Option<&Run> {
        let found = self.runs.get(&run);
        count_read(usize::from(found.is_some()));
        found.map(AsRef::as_ref)
    }

    pub fn basis(&self, run: RunId) -> Option<CheckCiPlace> {
        Some(CheckCiPlace {
            run,
            at: self.run(run)?.basis?,
        })
    }

    pub fn handoff(&self, run: RunId) -> Option<CheckCiPlace> {
        Some(CheckCiPlace {
            run,
            at: self.run(run)?.handoff?,
        })
    }

    pub fn startup(&self, run: RunId) -> impl Iterator<Item = CheckCiPlace> + '_ {
        self.run(run)
            .into_iter()
            .flat_map(|stored| stored.startup.iter())
            .map(move |at| {
                count_read(1);
                CheckCiPlace { run, at: *at }
            })
    }

    pub fn retired(&self, run: RunId, workflow: &str, call: &str) -> bool {
        self.run(run).is_some_and(|run| {
            let found = run.retired.contains(&(workflow.to_owned(), call.to_owned()));
            count_read(usize::from(found));
            found
        })
    }

    pub fn retirement_count(&self, run: RunId, workflow: &str, logical: &str) -> Option<usize> {
        let count = self
            .run(run)?
            .retirement_counts
            .get(&(workflow.to_owned(), logical.to_owned()))?;
        count_read(1);
        Some(*count)
    }

    pub fn predecessor(&self, run: RunId) -> Option<RunId> {
        self.run(run)?.predecessor
    }

    pub fn has_exact(&self, run: RunId) -> bool {
        self.run(run).is_some_and(|run| !run.exact.is_empty())
    }

    pub fn flat_workflow<'a>(&'a self, run: RunId, workflow: &'a str) -> impl Iterator<Item = CheckCiPlace> + 'a {
        self.run(run)
            .into_iter()
            .flat_map(move |run| {
                run.offered
                    .range((workflow.to_owned(), String::new())..)
                    .take_while(move |((name, _), _)| name == workflow)
                    .flat_map(|(_, binding)| std::iter::once(binding.origin).chain(binding.updates.iter().copied()))
            })
            .inspect(|_| count_read(1))
    }

    pub fn flat_workflows(&self, run: RunId) -> impl Iterator<Item = &str> {
        self.run(run)
            .into_iter()
            .flat_map(|run| run.offered.keys().map(|(workflow, _)| workflow.as_str()))
    }

    fn call_at(run: &Run, at: Seq) -> Option<&Call> {
        run.calls.get(run.exact_calls.get(&at)?)
    }

    pub fn cleanup_page(
        &self,
        run: RunId,
        pending: bool,
        after: Seq,
        limit: usize,
    ) -> impl Iterator<Item = CheckCiPlace> + '_ {
        self.run(run)
            .into_iter()
            .flat_map(move |stored| {
                stored.cleanup[usize::from(pending)]
                    .range((Excluded(after), std::ops::Bound::Unbounded))
                    .filter_map(|at| Self::call_at(stored, *at))
            })
            .take(limit)
            .map(|binding| {
                count_read(1);
                binding.origin
            })
    }

    pub fn dispatches(&self, run: RunId) -> impl Iterator<Item = CheckCiPlace> + '_ {
        self.run(run)
            .into_iter()
            .flat_map(|stored| stored.exact_calls.keys().filter_map(|at| Self::call_at(stored, *at)))
            .map(|binding| {
                count_read(1);
                binding.origin
            })
    }

    /// IDs already seen for this call before another dispatch is sent.
    pub fn ids_before_dispatch(&self, owner: RunId, workflow: &str, call: &str) -> impl Iterator<Item = u64> + '_ {
        let name = (workflow.to_owned(), call.to_owned());
        self.run(owner)
            .into_iter()
            .flat_map(move |run| {
                let refused = run.known_ids.get(&name).into_iter().flatten();
                let earlier = run
                    .calls
                    .get(&name)
                    .into_iter()
                    .flat_map(|binding| binding.excluded.iter().chain(&binding.ids));
                refused.chain(earlier).copied()
            })
            .inspect(|_| count_read(1))
    }

    pub fn excluded_ids(&self, owner: RunId, place: CheckCiPlace) -> impl Iterator<Item = u64> + '_ {
        self.run(owner)
            .and_then(|stored| Self::call_at(stored, place.at))
            .into_iter()
            .flat_map(|call| call.excluded.iter().copied())
            .inspect(|_| count_read(1))
    }

    pub fn without_limit(&self, run: RunId) -> impl Iterator<Item = CheckCiPlace> + '_ {
        self.run(run)
            .into_iter()
            .flat_map(|stored| stored.without_limit.values())
            .map(move |at| {
                count_read(1);
                CheckCiPlace { run, at: *at }
            })
    }

    pub fn updates(&self, owner: RunId, place: CheckCiPlace) -> impl Iterator<Item = CheckCiPlace> + '_ {
        self.run(owner)
            .and_then(|stored| Self::call_at(stored, place.at))
            .into_iter()
            .flat_map(|call| call.updates.iter().copied())
            .inspect(|_| count_read(1))
    }

    /// A bounded page of exact matches starting at the newest dispatch.
    pub fn matching(
        &self,
        run: RunId,
        key: &RequestKey,
        confirmed: bool,
        before: Option<Seq>,
        limit: usize,
    ) -> impl Iterator<Item = CheckCiPlace> + '_ {
        let lower = Included((key.clone(), confirmed, Seq(0)));
        // default: a lookup without a cursor starts with the newest position.
        let upper = before.map_or_else(
            || Included((key.clone(), confirmed, Seq(u64::MAX))),
            |at| Excluded((key.clone(), confirmed, at)),
        );
        self.run(run)
            .into_iter()
            .flat_map(move |stored| {
                stored
                    .exact
                    .range((lower.clone(), upper.clone()))
                    .rev()
                    .filter_map(|(_, binding)| stored.calls.get(binding))
            })
            .take(limit)
            .map(|binding| {
                count_read(1);
                binding.origin
            })
    }
}
