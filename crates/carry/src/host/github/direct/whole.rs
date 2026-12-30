//! One command judges a subset of the full workflows. The other workflows keep
//! their ordinary dispatch identities, including when the command falls back.
use super::super::{Part, Verdict, fast::Judgment};
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    call: String,
    commit: String,
    target: Option<String>,
    outcome: Outcome,
}

impl Saved {
    fn destination<'a>(&self, record: &'a Record) -> Result<&'a Target, String> {
        self.target
            .as_ref()
            .and_then(|key| record.targets.get(key))
            .ok_or_else(|| "Missing build destination".into())
    }
}

#[derive(Clone, Serialize, Deserialize)]
enum Outcome {
    Pending,
    Hosted(String),
    Failed(String),
    Passed,
}

pub(in crate::host::github) struct Proof {
    pub workflows: Vec<String>,
    pub machine: String,
    pub call: String,
}

impl<A: Api> GitHub<A> {
    async fn hosted_subset(
        &self,
        request: Request<'_>,
        base: &str,
        stop: &Stop,
        names: &[String],
        fallback: bool,
    ) -> Result<Option<Judgment>, Failed> {
        let mut given = request.given.clone();
        let full = &mut given.ci.as_mut().expect("whole workflows").full;
        full.workflows.retain(|w| names.contains(w) == fallback);
        if full.workflows.is_empty() {
            return Ok(Some(Judgment {
                verdict: Verdict::default(),
                runs: vec![],
            }));
        }
        if fallback {
            full.first_checks.clear();
        }
        self.judge_part(
            Request {
                given: &given,
                ..request
            },
            base,
            &Part::Whole,
            stop,
        )
        .await
    }

    pub(in crate::host::github) async fn batch_check(
        &self,
        request: Request<'_>,
        base: &str,
        stop: &Stop,
    ) -> Result<Option<(Judgment, Option<Proof>)>, Failed> {
        let ci = request.given.ci.as_ref();
        let all_hosted = async {
            Ok(self
                .judge_part(request, base, &Part::Whole, stop)
                .await?
                .map(|j| (j, None)))
        };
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
            Some(s) if !matches!(s.outcome, Outcome::Hosted(_)) => Some(s.destination(&record)?.machine.clone()),
            _ => self.tuned().direct.clone(),
        };
        let Some(machine) = machine else {
            if saved.is_none() && self.full_role(ci)?.is_ok() {
                record.whole = Some(Saved {
                    call,
                    commit: request.commit.into(),
                    target: None,
                    outcome: Outcome::Hosted(String::new()),
                });
                record.save(&dir)?;
            }
            drop(writer);
            return all_hosted.await;
        };
        let local: Pending<'_, _> = Box::pin(async {
            let result = match saved.map(|s| s.outcome) {
                Some(Outcome::Hosted(note)) if !self.fallback_cancelled(request, names, stop).await? => {
                    Outcome::Hosted(note)
                }
                Some(outcome @ (Outcome::Passed | Outcome::Failed(_))) => outcome,
                _ => self.build_whole(request, base, stop, &machine, &call, record).await?,
            };
            drop(writer);
            let fallback = if matches!(result, Outcome::Hosted(_)) {
                self.hosted_subset(request, base, stop, names, true).await?
            } else {
                None
            };
            Ok::<_, Failed>((result, fallback))
        });
        let hosted: Pending<'_, _> = Box::pin(self.hosted_subset(request, base, stop, names, false));
        let ((outcome, fallback), judged) = tokio::select! {
            biased;
            ()=stop.told()=>return Ok(None),
            result=async{tokio::try_join!(local,hosted)}=>result?,
        };
        let Some(mut judged) = judged else { return Ok(None) };
        let proof = match outcome {
            Outcome::Passed => Some(Proof {
                workflows: names.clone(),
                machine: machine.ssh.clone(),
                call,
            }),
            Outcome::Failed(why) => {
                append(&mut judged.verdict.failed, Some(why));
                None
            }
            Outcome::Hosted(note) => {
                let Some(more) = fallback else {
                    return Ok(None);
                };
                if !note.is_empty() {
                    judged.verdict.notes.push(note);
                }
                append(&mut judged.verdict.failed, more.verdict.failed);
                append(&mut judged.verdict.held, more.verdict.held);
                append(&mut judged.verdict.by, more.verdict.by);
                judged.verdict.notes.extend(more.verdict.notes);
                judged.verdict.observations.extend(more.verdict.observations);
                judged.runs.extend(more.runs);
                let all = &ci.expect("whole workflows").full.workflows;
                judged
                    .runs
                    .sort_by_key(|run| all.iter().position(|name| name == &run.workflow));
                None
            }
            Outcome::Pending => unreachable!("an unfinished command cannot judge a batch"),
        };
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
            outcome: Outcome::Pending,
        });
        let save = |record: &mut Record, outcome: Outcome| -> Result<Outcome, Failed> {
            // With no runner the ordinary full check holds. A retry may try the machine again.
            if !matches!(outcome, Outcome::Hosted(_)) || self.full_role(Some(ci))?.is_ok() {
                record.whole.as_mut().expect("whole call").outcome = outcome.clone();
                record.save(&dir)?;
            }
            Ok(outcome)
        };
        let label = format!("ssh/{}", machine.ssh);
        let _slot = machines.whole(&label).await;
        if machines.away(&label) {
            return save(&mut record, Outcome::Hosted(String::new()));
        }
        let queued = waiting.elapsed().as_millis() as u64;
        let started = Instant::now();
        let running = machines
            .history
            .running(&machine.ssh, "whole", request.work, created, queued);
        self.refuses_not_by(request.commit).await?;
        let with = Self::network_of(&self.project.repo, None).await?;
        let away = || {
            let say = machines.answered(&label, false);
            machines.history.check(
                &machine.ssh,
                service::machine::Check {
                    work: request.work.0,
                    kind: "whole",
                    asked: created,
                    waited: queued,
                    ran: started.elapsed().as_millis() as u64,
                    hosted: true,
                },
            );
            Outcome::Hosted(if say {
                "The machine is away. Running the whole check hosted.".into()
            } else {
                String::new()
            })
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
        let failed = results.as_ref().is_ok_and(|run| {
            !run.unbuilt.is_empty() || run.cases.iter().any(|c| c.outcome == results::Outcome::Failed)
        });
        let complete = results.as_ref().is_ok_and(|run| {
            run.deferred == Some(0)
                && names.iter().all(|name| {
                    run.cases.iter().any(|c| {
                        c.test.unit == "checks" && c.test.name == *name && c.outcome == results::Outcome::Passed
                    })
                })
        });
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
        let result = if failed {
            Outcome::Failed(report)
        } else if complete && reading.jobs[0].passed == Some(true) {
            Outcome::Passed
        } else {
            reading.jobs[0].passed = None;
            Outcome::Hosted(format!(
                "The machine gave no verdict. Running these checks hosted.\n{report}"
            ))
        };
        let result = save(&mut record, result)?;
        drop(running);
        machines.history.answer(request.work, &reading);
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
                    && matches!(s.outcome, Outcome::Passed)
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
