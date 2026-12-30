//! The basis and hosted operations a formal lot can recover from its preceding check.

use std::collections::BTreeMap;
#[cfg(test)]
use std::collections::BTreeSet;
use std::future::Future;
use std::sync::Arc;

use decide::{CellId, RunId};
use store::WorkNumber;
#[cfg(test)]
use work::timed::Source;
use work::{CheckCiBasis, CheckCiMember, CheckCiOperation, CheckCiPlace, Time, Work};

use super::lot::InLot;
use crate::held::Stop;
use crate::host::{Failed, LotEntry};

#[cfg(test)]
mod tests;

struct Member {
    number: WorkNumber,
    run: RunId,
    cell: CellId,
    kept: Arc<Work>,
    head: String,
}

impl Member {
    fn predecessor(&self) -> Option<(RunId, bool)> {
        let records = &self.kept.records;
        let start = records.started_of(self.run)?.at;
        let (previous, abandoned, finished) = records.latest_run_of_before([&self.cell], Some(start))?;
        if !abandoned || finished {
            return None;
        }
        let began = records.started_of(previous)?.at;
        let released = records
            .resumed_at()
            .filter(|released| began < *released && *released < start);
        let paused = released.is_some_and(|released| {
            let before = records.pauses.partition_point(|pause| pause.at < released);
            records.pauses[..before]
                .iter()
                .rev()
                .take_while(|pause| pause.at > began)
                .any(|pause| pause.paused && pause.counts())
        });
        Some((previous, paused))
    }
}

#[derive(Default)]
pub(super) struct Gathered {
    members: BTreeMap<usize, Member>,
    choice: Option<Option<Arc<Choice>>>,
    commits: BTreeMap<usize, String>,
    rejected: bool,
}

struct Choice {
    members: Vec<CheckCiMember>,
    dates: Vec<Time>,
    basis: CheckCiPlace,
    predecessor: Option<RunId>,
}

pub(super) struct Rebuilt {
    pub(super) commit: String,
    pub(super) parent: String,
    choice: Arc<Choice>,
}

fn basis(work: &Work, run: RunId) -> Option<(CheckCiPlace, &CheckCiBasis)> {
    let place = work.check_recovery.basis(run)?;
    let CheckCiOperation::Basis(basis) = &work.check_ci.get(&(place.run, place.at))?.operation else {
        return None;
    };
    Some((place, basis))
}

fn adopted(work: &Work, run: RunId) -> Option<(CheckCiPlace, &[CheckCiPlace])> {
    let place = work.check_recovery.handoff(run)?;
    let CheckCiOperation::Adopt { basis, operations } = &work.check_ci.get(&(place.run, place.at))?.operation else {
        return None;
    };
    Some((*basis, operations))
}

#[cfg(test)]
fn recorded_operations(work: &Work, run: RunId, candidate: &str) -> Vec<CheckCiPlace> {
    use CheckCiOperation::*;
    let mut calls = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let claims: BTreeSet<_> = work
        .check_ci_of(run)
        .filter_map(|entry| match &entry.operation {
            Claim { workflow, call } => Some((workflow.as_str(), call.as_str())),
            _ => None,
        })
        .collect();
    let inherited = adopted(work, run)
        .into_iter()
        .flat_map(|(_, operations)| operations.iter())
        .filter_map(|place| work.check_ci.get(&(place.run, place.at)));
    let entries: Vec<_> = inherited.chain(work.check_ci_of(run)).collect();
    let mut active = BTreeMap::new();
    let mut confirmed = BTreeSet::new();
    for entry in &entries {
        match &entry.operation {
            Dispatch {
                workflow,
                call,
                commit,
                evidence,
                prefix_completion: None,
                ..
            } if commit.as_deref() == Some(candidate)
                && (entry.run == run || claims.contains(&(workflow.as_str(), call.as_str()))) =>
            {
                if let Some(evidence) = evidence
                    && let Some(request) = &evidence.request
                    && matches!(request.role, Source::First | Source::Full)
                {
                    let key = (workflow.as_str(), call.as_str());
                    let group = (
                        workflow.as_str(),
                        request.role == Source::First,
                        request.again,
                        evidence.repository.as_str(),
                        evidence.reference.as_str(),
                        request.source.as_str(),
                        request
                            .inputs_without_call
                            .as_deref()
                            .filter(|digest| digest.starts_with("sha256:workflow-inputs:v2:"))
                            // default: older records preserve distinct wire maps when equivalence cannot be proven.
                            .unwrap_or(&evidence.input_digest),
                    );
                    active.insert(key, (entry.at, group));
                    confirmed.remove(&key);
                }
            }
            Retire { workflow, call } | DispatchRefused { workflow, call } => {
                active.remove(&(workflow.as_str(), call.as_str()));
            }
            DispatchReceipt { workflow, call, .. }
            | Listed {
                workflow,
                call,
                confirmed: Some(_),
                ..
            } => {
                confirmed.insert((workflow.as_str(), call.as_str()));
            }
            _ => {}
        }
    }
    // Keep the latest confirmed dispatch per equivalent request and all outstanding requests.
    let mut latest = BTreeMap::new();
    for (key, &(at, group)) in &active {
        if confirmed.contains(key) {
            let last = latest.entry(group).or_insert(at);
            *last = (*last).max(at);
        }
    }
    active.retain(|key, (at, group)| !confirmed.contains(key) || latest.get(group) == Some(&*at));
    entries
        .into_iter()
        .filter_map(|entry| {
            let include = match &entry.operation {
                Dispatch { workflow, call, .. }
                    if active
                        .get(&(workflow.as_str(), call.as_str()))
                        .is_some_and(|(at, ..)| *at == entry.at) =>
                {
                    calls.insert((workflow.as_str(), call.as_str()));
                    true
                }
                DispatchReceipt { workflow, call, run } if calls.contains(&(workflow.as_str(), call.as_str())) => {
                    ids.insert(run.id);
                    true
                }
                Listed {
                    workflow,
                    call,
                    confirmed,
                    ..
                } if calls.contains(&(workflow.as_str(), call.as_str())) => {
                    if let Some(confirmed) = confirmed {
                        ids.insert(confirmed.id);
                    }
                    true
                }
                Cancel { id, workflow, call, .. } => {
                    ids.contains(id) && calls.contains(&(workflow.as_str(), call.as_str()))
                }
                CancelReply { id, .. } | Rerun { id, .. } | RerunAccepted { id, .. } | RerunRefused { id, .. } => {
                    ids.contains(id)
                }
                _ => false,
            };
            include.then_some(CheckCiPlace {
                run: entry.run,
                at: entry.at,
            })
        })
        .collect()
}

fn choose<'a>(main: &str, members: impl IntoIterator<Item = &'a Member>) -> Option<Choice> {
    let members: Vec<_> = members.into_iter().collect();
    let tail = members.last()?;
    let own = basis(&tail.kept, tail.run);
    let (record, original, predecessor) = if let Some((_, own)) = own {
        if let Some(previous) = tail.kept.check_recovery.predecessor(tail.run) {
            let (reference, _) = basis(&tail.kept, previous)?;
            (reference, own, Some(previous))
        } else {
            let (reference, _) = adopted(&tail.kept, tail.run)?;
            (reference, own, None)
        }
    } else {
        let preceding: Vec<_> = members
            .iter()
            .map(|member| member.predecessor())
            .collect::<Option<_>>()?;
        let &(previous_tail, _) = preceding.last()?;
        if !preceding.iter().any(|(_, paused)| *paused) {
            return None;
        }
        let (record, original) = basis(&tail.kept, previous_tail)?;
        if (original.members.iter().map(|member| member.run)).ne(preceding.into_iter().map(|(run, _)| run)) {
            return None;
        }
        let index = &tail.kept.check_recovery;
        if !index.has_exact(previous_tail) {
            return None;
        }
        (record, original, Some(previous_tail))
    };
    if original.main != main || original.members.len() != members.len() {
        return None;
    }
    let dates = members
        .iter()
        .zip(&original.members)
        .map(|(member, original)| {
            if member.number.0 != original.work
                || member.head != original.head
                || own.is_some() && member.run != original.run
            {
                return None;
            }
            let began = work::sessions::began_at(&member.kept, original.date_run, 1)?;
            member.kept.time_of(began)
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Choice {
        members: original.members.clone(),
        dates,
        basis: record,
        predecessor,
    })
}

/// Rebuilds a candidate with its original date, then waits for every candidate ID to match before any can be used.
/// An inner `None` selects the normal construction path. An outer `None` means the check was stopped.
pub(super) async fn rebuild<F, Built>(
    lot: Option<&InLot>,
    stop: &Stop,
    number: WorkNumber,
    main: &str,
    head: &str,
    make: F,
) -> Result<Option<Option<Rebuilt>>, Failed>
where
    F: FnOnce(String, Time) -> Built,
    Built: Future<Output = Result<Option<String>, Failed>>,
{
    let Some((run, cell, kept)) = stop.formal_check() else {
        return Ok(Some(None));
    };
    let member = Member {
        number,
        run,
        cell: cell.clone(),
        kept: kept.clone(),
        head: head.into(),
    };
    let choice = if let Some(lot) = lot {
        lot.gather.set(|state| {
            let recovery = &mut state.recovery;
            recovery.members.insert(lot.at, member);
            if recovery.choice.is_none() && recovery.members.len() == lot.list.len() {
                recovery.choice = Some(choose(main, recovery.members.values()).map(Arc::new));
            }
        });
        let Some(choice) = lot.gather.when(stop, |state| state.recovery.choice.clone()).await else {
            return Ok(None);
        };
        choice
    } else {
        choose(main, [&member]).map(Arc::new)
    };
    let Some(choice) = choice else { return Ok(Some(None)) };
    // default: the only member of a check has place zero.
    let at = lot.map_or(0, |lot| lot.at);
    let before = if let Some(lot) = lot.filter(|_| at > 0) {
        let Some(before) = lot
            .gather
            .when(stop, |state| {
                let recovery = &state.recovery;
                if recovery.rejected {
                    Some(None)
                } else {
                    recovery.commits.get(&(at - 1)).cloned().map(Some)
                }
            })
            .await
        else {
            return Ok(None);
        };
        let Some(before) = before else { return Ok(Some(None)) };
        before
    } else {
        main.into()
    };
    let candidate = make(before.clone(), choice.dates[at]).await?;
    let candidate = candidate.filter(|commit| *commit == choice.members[at].commit);
    if let Some(lot) = lot {
        lot.gather.set(|state| {
            let recovery = &mut state.recovery;
            if let Some(candidate) = &candidate {
                recovery.commits.insert(at, candidate.clone());
            } else {
                recovery.rejected = true;
            }
        });
        let Some(matches) = lot
            .gather
            .when(stop, |state| {
                let recovery = &state.recovery;
                if recovery.rejected {
                    Some(false)
                } else {
                    (recovery.commits.len() == lot.list.len()).then_some(true)
                }
            })
            .await
        else {
            return Ok(None);
        };
        if !matches {
            return Ok(Some(None));
        }
    }
    Ok(Some(candidate.map(|commit| Rebuilt {
        commit,
        parent: before,
        choice,
    })))
}

/// Saves the actual candidates before the host judges them, and takes over the prior dispatches before using them.
pub(super) async fn keep(
    lot: Option<&InLot>,
    stop: &Stop,
    main: &str,
    entries: &[LotEntry],
    rebuilt: Option<&Rebuilt>,
) -> Result<(), Failed> {
    let Some((run, _, kept)) = stop.formal_check() else {
        return Ok(());
    };
    // default: a check of one work only needs its own run.
    let runs: Vec<_> = lot.map_or_else(
        || vec![run],
        |lot| {
            lot.gather
                .read(|state| state.recovery.members.values().map(|member| member.run).collect())
        },
    );
    let dates = rebuilt.map(|rebuilt| rebuilt.choice.members.as_slice());
    let actual = CheckCiBasis {
        main: main.into(),
        members: entries
            .iter()
            .zip(runs)
            .enumerate()
            .map(|(at, (entry, run))| CheckCiMember {
                work: entry.work,
                run,
                // default: a newly made candidate uses this check's own date.
                date_run: dates.map_or(run, |dates| dates[at].date_run),
                head: entry.head.clone(),
                commit: entry.commit.clone(),
            })
            .collect(),
    };
    if let Some(rebuilt) = rebuilt.filter(|_| kept.check_recovery.handoff(run).is_none())
        && let Some(predecessor) = rebuilt.choice.predecessor
    {
        stop.keep_check_ci(CheckCiOperation::Handoff {
            basis: rebuilt.choice.basis,
            predecessor,
        })
        .await?;
    }
    if basis(kept, run).is_none_or(|(_, basis)| *basis != actual) {
        stop.keep_check_ci(CheckCiOperation::Basis(actual)).await?;
    }
    if let Some(predecessor) = rebuilt.and_then(|rebuilt| rebuilt.choice.predecessor) {
        stop.recover_predecessor(predecessor);
    }
    Ok(())
}
