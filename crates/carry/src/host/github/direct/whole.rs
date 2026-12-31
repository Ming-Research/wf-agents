//! One command on the machine judges the full workflows named for it. The others, and those it gives no verdict on, run
//! hosted under their ordinary dispatch identities.
use super::super::{Part, Verdict, fast::Judgment};
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    call: String,
    commit: String,
    target: Option<String>,
    /// None while the command runs.
    outcome: Option<Outcome>,
}

impl Saved {
    fn destination<'a>(&self, record: &'a Record) -> Result<&'a Target, String> {
        self.target
            .as_ref()
            .and_then(|key| record.targets.get(key))
            .ok_or_else(|| "Missing build destination".into())
    }
}

/// What the machine's one reply says of the workflows it was given.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Outcome {
    passed: Vec<String>,
    /// What failed, by name, and the reply in words where anything did.
    failed: Vec<String>,
    report: Option<String>,
    /// The workflows with no verdict, which run hosted, and why where it is worth saying.
    missing: Vec<String>,
    note: Option<String>,
}

impl Outcome {
    fn hosted(names: &[String], note: Option<String>) -> Self {
        Self {
            missing: names.to_vec(),
            note,
            ..Self::default()
        }
    }

    /// A workflow is judged by the case the command gives in its name.
    fn read(names: &[String], results: &Result<results::Run, String>, ended_well: bool) -> Self {
        use results::Outcome::{Failed, Passed};
        // default: a reply that cannot be read is no verdict, and each workflow runs hosted.
        let Ok(run) = results else {
            return Self::hosted(names, None);
        };
        let became = |name: &String, outcome| {
            (run.cases.iter()).any(|c| c.test.unit == "checks" && &c.test.name == name && c.outcome == outcome)
        };
        let mut failed: Vec<String> = run.unbuilt.iter().map(|one| one.unit.clone()).collect();
        failed.extend(
            (run.cases.iter())
                .filter(|c| c.outcome == Failed)
                .map(|c| c.test.name.clone()),
        );
        // A pass counts only where the command left no file out.
        let (passed, rest): (Vec<_>, Vec<_>) = names
            .iter()
            .cloned()
            .partition(|name| run.deferred == Some(0) && became(name, Passed));
        let missing: Vec<_> = rest.into_iter().filter(|name| !became(name, Failed)).collect();
        // The command says it failed and names nothing that did.
        if !ended_well && failed.is_empty() && missing.is_empty() {
            return Self::hosted(names, None);
        }
        Self {
            passed,
            failed,
            missing,
            ..Self::default()
        }
    }

    /// Whether the machine judged any part, which a later try keeps.
    fn judged(&self) -> bool {
        !self.passed.is_empty() || !self.failed.is_empty()
    }
}

pub(in crate::host::github) struct Proof {
    pub workflows: Vec<String>,
    pub machine: String,
    pub call: String,
}

impl<A: Api> GitHub<A> {
    /// These workflows, hosted. Each goes on to its end, so that the mender gets every failure at once.
    async fn hosted(
        &self,
        request: Request<'_>,
        base: &str,
        stop: &Stop,
        workflows: Vec<String>,
    ) -> Result<Option<Judgment>, Failed> {
        if workflows.is_empty() {
            return Ok(Some(Judgment {
                verdict: Verdict::default(),
                runs: vec![],
            }));
        }
        let mut judged = self.judge_to_the_end(workflows, request, base, stop).await?;
        if let Some(Judgment { verdict, .. }) = &mut judged {
            verdict.names = match &verdict.part {
                Some(Part::Named { tests, checks, .. }) => [&tests[..], &checks[..]].concat(),
                Some(Part::Workflows(workflows)) => workflows.clone(),
                _ => Vec::new(),
            };
        }
        Ok(judged)
    }

    pub(in crate::host::github) async fn batch_check(
        &self,
        request: Request<'_>,
        base: &str,
        stop: &Stop,
    ) -> Result<Option<(Judgment, Option<Proof>)>, Failed> {
        let ci = request.given.ci.as_ref();
        // default: a project with no workflows is refused by what judges them.
        let all = ci.map_or_else(Vec::new, |ci| ci.full.workflows.clone());
        let all_hosted = async { Ok(self.hosted(request, base, stop, all.clone()).await?.map(|j| (j, None))) };
        let Some(whole) = ci.and_then(|c| c.full.whole.as_ref()) else {
            return all_hosted.await;
        };
        let names = &whole.workflows;
        let key = format!(
            "whole/{}/{}/{base}/{}/{names:?}",
            request.work.0,
            request.asking.call_name(),
            request.commit
        );
        let call = uuid::Uuid::new_v5(&self.config.installation, key.as_bytes())
            .simple()
            .to_string();
        let writer = tokio::select! {
            () = stop.told() => return Ok(None),
            guard = self.config.machines.writer(request.work) => guard,
        };
        let dir = self.direct_dir(request.work);
        let mut record = Record::read(&dir)?;
        let saved = record.whole.take().filter(|s| s.call == call);
        // A retry belongs to the original destination, even if the settings changed.
        let machine = match &saved {
            Some(s) if s.outcome.as_ref().is_none_or(Outcome::judged) => Some(s.destination(&record)?.machine.clone()),
            _ => self.tuned().direct.clone(),
        };
        let Some(machine) = machine else {
            if saved.is_none() && self.full_role(ci)?.is_ok() {
                record.whole = Some(Saved {
                    call,
                    commit: request.commit.into(),
                    target: None,
                    outcome: Some(Outcome::hosted(names, None)),
                });
                record.save(&dir)?;
            }
            drop(writer);
            return all_hosted.await;
        };
        let local: Pending<'_, _> = Box::pin(async {
            let result = match saved.and_then(|s| s.outcome) {
                Some(outcome)
                    if outcome.missing.is_empty()
                        || !self.fallback_cancelled(request, &outcome.missing, stop).await? =>
                {
                    outcome
                }
                _ => self.build_whole(request, base, stop, &machine, &call, record).await?,
            };
            drop(writer);
            let missing = self.hosted(request, base, stop, result.missing.clone()).await?;
            Ok::<_, Failed>((result, missing))
        });
        let others = all.iter().filter(|name| !names.contains(name)).cloned().collect();
        let hosted: Pending<'_, _> = Box::pin(self.hosted(request, base, stop, others));
        let ((outcome, missing), judged) = tokio::select! {
            biased;
            ()=stop.told()=>return Ok(None),
            result=async{tokio::try_join!(local,hosted)}=>result?,
        };
        let (Some(mut judged), Some(more)) = (judged, missing) else {
            return Ok(None);
        };
        let verdict = &mut judged.verdict;
        append(&mut verdict.failed, outcome.report);
        append(&mut verdict.failed, more.verdict.failed);
        append(&mut verdict.held, more.verdict.held);
        append(&mut verdict.by, more.verdict.by);
        verdict.names.extend(outcome.failed);
        verdict.names.extend(more.verdict.names);
        verdict.notes.extend(outcome.note);
        verdict.notes.extend(more.verdict.notes);
        verdict.observations.extend(more.verdict.observations);
        judged.runs.extend(more.runs);
        (judged.runs).sort_by_key(|run| all.iter().position(|name| name == &run.workflow));
        let proof = (!outcome.passed.is_empty()).then(|| Proof {
            workflows: outcome.passed,
            machine: machine.ssh.clone(),
            call,
        });
        Ok(Some((judged, proof)))
    }

    async fn build_whole(
        &self,
        request: Request<'_>,
        base: &str,
        stop: &Stop,
        machine: &Direct,
        call: &str,
        mut record: Record,
    ) -> Result<Outcome, Failed> {
        let ci = request.given.ci.as_ref().expect("whole workflows");
        let whole = ci.full.whole.as_ref().expect("whole workflows");
        let limit = flow::agents::span(&whole.too_long)?;
        let names = &whole.workflows;
        let command = ci.fast.direct.as_deref().ok_or("Missing direct command")?;
        let machines = &self.config.machines;
        let created = machines.now()?.0;
        let waiting = Instant::now();
        let dir = self.direct_dir(request.work);
        let mut input = self.work_input(request.work);
        let target = format!("{}:{}", machine.ssh, input["repository"].as_str().expect("repository"));
        record.whole = Some(Saved {
            call: call.into(),
            commit: request.commit.into(),
            target: Some(target),
            outcome: None,
        });
        let save = |record: &mut Record, outcome: Outcome| -> Result<Outcome, Failed> {
            // With no runner the ordinary full check holds. A retry may try the machine again.
            if outcome.missing.is_empty() || self.full_role(Some(ci))?.is_ok() {
                record.whole.as_mut().expect("whole call").outcome = Some(outcome.clone());
                record.save(&dir)?;
            }
            Ok(outcome)
        };
        let label = format!("ssh/{}", machine.ssh);
        let _slot = machines.whole(&label).await;
        if machines.away(&label) {
            return save(&mut record, Outcome::hosted(names, None));
        }
        let queued = waiting.elapsed().as_millis() as u64;
        let started = Instant::now();
        self.refuses_not_by(request.commit).await?;
        let with = Self::network_of(&self.project.repo, None).await?;
        let away = || {
            let say = machines.answered(&label, false);
            let note = "The machine is away. Running the whole check hosted.";
            Outcome::hosted(names, say.then(|| note.into()))
        };
        if !self
            .send_build(machine, command, request, &mut record, &input, with)
            .await?
        {
            return save(&mut record, away());
        }
        input["base"] = json!(base);
        input["commit"] = json!(request.commit);
        input["call"] = json!(call);
        input["tests"] = json!([]);
        input["checks"] = json!(names);
        input["seconds"] = json!(limit.as_secs());
        input["test_seconds"] = json!(stop.test_seconds());
        let reply = self
            .ssh
            .command(
                &machine.ssh,
                &remote(command, Kind::Whole.word(), limit),
                format!("{input}\n").as_bytes(),
                limit,
            )
            .await;
        let results = results::direct(reply.stdout, call, request.commit);
        if matches!(reply.status, None | Some(255)) && results.is_err() {
            return save(&mut record, away());
        }
        machines.answered(&label, true);
        let mut result = Outcome::read(names, &results, reply.status == Some(0));
        let finished = Finished {
            kind: Kind::Whole,
            machine: label,
            created,
            queued,
            millis: started.elapsed().as_millis() as u64,
            status: reply.status,
            results,
        };
        let named = Named {
            checks: names.clone(),
            ..Named::default()
        };
        let (report, mut reading) = self.direct_report(
            request,
            &named,
            stop,
            self.base_at(base.into()).await?,
            limit.as_secs(),
            finished,
        )?;
        if !result.missing.is_empty() {
            let missing = result.missing.join(", ");
            let mut note = format!("The machine gave no verdict on {missing}. Running it hosted.");
            if result.failed.is_empty() {
                reading.jobs[0].passed = None;
                note = format!("{note}\n{report}");
            }
            result.note = Some(note);
        }
        result.report = (!result.failed.is_empty()).then_some(report);
        let result = save(&mut record, result)?;
        stop.timed(reading);
        Ok(result)
    }

    pub(in crate::host::github) async fn promote(
        &self,
        work: WorkNumber,
        tip: &str,
        publication: &str,
    ) -> Result<(), String> {
        let made: super::super::api::NewCheckRun = serde_json::from_str(publication).map_err(|e| e.to_string())?;
        let text: Value = serde_json::from_str(&made.text).map_err(|e| e.to_string())?;
        if text["version"] != 2 {
            return Ok(());
        }
        let machines = &self.config.machines;
        let _writer = machines.writer(work).await;
        let record = Record::read(&self.direct_dir(work))?;
        let saved = record
            .whole
            .as_ref()
            .filter(|s| {
                s.commit == tip
                    && s.outcome.as_ref().is_some_and(|o| !o.passed.is_empty())
                    && text["runs"]
                        .as_array()
                        .is_some_and(|runs| runs.iter().any(|r| r["call"] == s.call))
            })
            .ok_or("Missing passing machine build")?;
        let target = saved.destination(&record)?;
        let _slot = machines.whole(&format!("ssh/{}", target.machine.ssh)).await;
        // Main may have moved since the push was confirmed, while we waited for the machine.
        if self.api.branch_head(&self.project.main).await.map_err(|e| e.why)? != tip {
            return Ok(());
        }
        let limit = Duration::from_secs(60);
        let input = json!({"repository":target.repository,"installation":self.config.installation.to_string(),"work":work.0,"commit":tip,"call":saved.call});
        let reply = self
            .ssh
            .command(
                &target.machine.ssh,
                &remote(&target.command, "main", limit),
                format!("{input}\n").as_bytes(),
                limit,
            )
            .await;
        if reply.status != Some(0) {
            return Err(format!("The main command failed on {} for {tip}.", target.machine.ssh));
        }
        Ok(())
    }
}

fn append(text: &mut Option<String>, more: Option<String>) {
    if let Some(more) = more {
        *text = Some(match text.take() {
            Some(first) => format!("{first}\n{more}"),
            None => more,
        });
    }
}
